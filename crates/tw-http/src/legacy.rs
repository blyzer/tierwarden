//! `Legacy`: forward to CPA without parsing or buffering (D01 §A4 «Contrato de Legacy», D05 F0).
//!
//! - HTTP and SSE: the request goes out with the same method, path, headers (case included) and streaming
//!   body; CPA's response comes back the same way. hyper re-frames the body (chunk boundaries may move) but
//!   the bytes, the status and the headers are CPA's.
//! - WebSocket and any other `Upgrade`: the handshake is forwarded like any request; on CPA's `101` both
//!   sockets are joined with `copy_bidirectional`, without parsing or re-framing WS frames (D05 §5 P1).
//! - Retries (class L): responses are never retried; a connection refused or closed before the request was
//!   sent is retried by [`LegacyUpstream`] within its budget, and then the client gets the limit response
//!   of D01 ([`LimitResponse`]: `503` or `429` with `Retry-After`). The same applies to the WS handshake.
//! - Recording (G12): with a recorder, bodies and tunneled bytes are copied to the capture as they pass.

use bytes::Bytes;
use http::header::{CONNECTION, CONTENT_TYPE, HeaderValue, RETRY_AFTER, UPGRADE};
use http::uri::PathAndQuery;
use http::{Request, Response, StatusCode, Uri, Version};
use http_body_util::{Either, Full};
use hyper::body::Incoming;
use hyper::upgrade::OnUpgrade;
use hyper_util::rt::TokioIo;
use serde_json::json;
use tracing::{debug, warn};
use tw_record::ws::{Deflate, Direction};
use tw_record::{BodyDir, Recorder, RequestHead, Tap};
use tw_upstream::{LegacyUpstream, SendError};

use crate::server::DrainGuard;
use crate::tap::{TapBody, TapIo};

/// Body of a `Legacy` response: CPA's stream (tapped when recording), or a small error generated here.
pub type LegacyBody = Either<TapBody<Incoming>, Full<Bytes>>;

/// The limit response sent when CPA stays unreachable (D01 U7: `503`, or `429` if omp only falls back on
/// it). D05 §9.2 proposes `Retry-After: 5`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitResponse {
    status: StatusCode,
    retry_after_secs: u32,
}

/// The limit status is neither `503` nor `429`.
#[derive(Debug, thiserror::Error)]
#[error("limit status must be 503 or 429, got {0}")]
pub struct InvalidLimitStatus(pub u16);

impl LimitResponse {
    /// `status` must be `503` or `429`.
    pub fn new(status: u16, retry_after_secs: u32) -> Result<Self, InvalidLimitStatus> {
        let status = match status {
            503 => StatusCode::SERVICE_UNAVAILABLE,
            429 => StatusCode::TOO_MANY_REQUESTS,
            other => return Err(InvalidLimitStatus(other)),
        };
        Ok(Self {
            status,
            retry_after_secs,
        })
    }

    /// Status of the limit response.
    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// `Retry-After` of the limit response, in seconds.
    pub fn retry_after_secs(&self) -> u32 {
        self.retry_after_secs
    }
}

impl Default for LimitResponse {
    fn default() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            retry_after_secs: 5,
        }
    }
}

/// Serves every request by forwarding it to CPA.
#[derive(Clone, Debug)]
pub struct LegacyExecutor {
    upstream: LegacyUpstream,
    limit: LimitResponse,
    recorder: Option<Recorder>,
    inject_limit: bool,
}

impl LegacyExecutor {
    /// Executor forwarding to `upstream`, answering `limit` when it stays unreachable.
    pub fn new(upstream: LegacyUpstream, limit: LimitResponse) -> Self {
        Self {
            upstream,
            limit,
            recorder: None,
            inject_limit: false,
        }
    }

    /// Answers every request with the limit response at once, without contacting CPA. For the U7 live test
    /// (D01 F0): does omp change model on `503`/`429` with `Retry-After`?
    #[must_use]
    pub fn with_inject_limit(mut self, inject: bool) -> Self {
        self.inject_limit = inject;
        self
    }

    /// Records every exchange with `recorder` (G12).
    #[must_use]
    pub fn with_recorder(mut self, recorder: Recorder) -> Self {
        self.recorder = Some(recorder);
        self
    }

    pub(crate) async fn handle(
        &self,
        mut req: Request<Incoming>,
        drain: DrainGuard,
    ) -> Response<LegacyBody> {
        let client_upgrade = if is_upgrade_request(&req) {
            Some(hyper::upgrade::on(&mut req))
        } else {
            req.extensions_mut().remove::<OnUpgrade>();
            None
        };
        let method = req.method().clone();
        let path = req.uri().path().to_owned();
        let tap = self.recorder.as_ref().map(|recorder| {
            recorder.begin(RequestHead::new(
                req.method(),
                req.uri(),
                req.version(),
                req.headers(),
            ))
        });
        if self.inject_limit {
            debug!(%method, %path, status = %self.limit.status, "injecting the limit response (U7)");
            note(
                &tap,
                format!(
                    "limit response {} injected (U7)",
                    self.limit.status.as_u16()
                ),
            );
            return error_response(
                self.limit.status,
                Some(self.limit.retry_after_secs),
                "upstream_unavailable",
                "tierwarden_injected_limit",
                "limit response injected by tierwarden for the U7 test".to_owned(),
            );
        }
        let req = into_origin_form(req)
            .map(|body| TapBody::new(body, tap.clone().map(|t| (t, BodyDir::Request))));

        match self.upstream.send(req).await {
            Ok(mut response) => {
                if let Some(tap) = &tap {
                    tap.response_head(response.status().as_u16(), response.headers());
                }
                if response.status() == StatusCode::SWITCHING_PROTOCOLS {
                    let Some(client_upgrade) = client_upgrade else {
                        warn!(%method, %path, "legacy upstream switched protocols on a request that asked for no upgrade");
                        note(&tap, "502: unexpected 101".to_owned());
                        return error_response(
                            StatusCode::BAD_GATEWAY,
                            None,
                            "upstream_error",
                            "legacy_unexpected_upgrade",
                            "legacy upstream switched protocols on a request without Upgrade"
                                .to_owned(),
                        );
                    };
                    let upstream_upgrade = hyper::upgrade::on(&mut response);
                    if let Some(tap) = &tap {
                        let extensions = response.headers().get("sec-websocket-extensions");
                        tap.ws_open(
                            extensions
                                .and_then(|v| v.to_str().ok())
                                .and_then(Deflate::negotiated),
                        );
                    }
                    tokio::spawn(tunnel(client_upgrade, upstream_upgrade, tap.clone(), drain));
                }
                response.map(|body| {
                    Either::Left(TapBody::new(body, tap.map(|t| (t, BodyDir::Response))))
                })
            }
            Err(error @ SendError::Unavailable { .. }) => {
                warn!(%method, %path, %error, status = %self.limit.status, "answering with the limit response");
                note(
                    &tap,
                    format!("limit response {}: {error}", self.limit.status.as_u16()),
                );
                error_response(
                    self.limit.status,
                    Some(self.limit.retry_after_secs),
                    "upstream_unavailable",
                    "legacy_upstream_unavailable",
                    error.to_string(),
                )
            }
            Err(error @ SendError::Failed(_)) => {
                warn!(%method, %path, %error, "legacy exchange failed after sending; not retried");
                note(&tap, format!("502: {error}"));
                error_response(
                    StatusCode::BAD_GATEWAY,
                    None,
                    "upstream_error",
                    "legacy_upstream_failed",
                    error.to_string(),
                )
            }
        }
    }
}

/// HTTP/1.1 upgrade request: an `Upgrade` header and the `upgrade` token in `Connection` (RFC 9110 §7.8).
fn is_upgrade_request<B>(req: &Request<B>) -> bool {
    req.version() == Version::HTTP_11
        && req.headers().contains_key(UPGRADE)
        && req.headers().get_all(CONNECTION).iter().any(|value| {
            value.to_str().is_ok_and(|value| {
                value
                    .split(',')
                    .any(|token| token.trim().eq_ignore_ascii_case("upgrade"))
            })
        })
}

/// CPA is not a forward proxy: an absolute-form target (`http://host/path`) goes out as `/path`. The
/// `Host` header is left as the client sent it.
fn into_origin_form<B>(mut req: Request<B>) -> Request<B> {
    if req.uri().scheme().is_some() {
        let path_and_query = req
            .uri()
            .path_and_query()
            .cloned()
            .unwrap_or_else(|| PathAndQuery::from_static("/"));
        *req.uri_mut() = Uri::from(path_and_query);
    }
    req
}

fn note(tap: &Option<Tap>, text: String) {
    if let Some(tap) = tap {
        tap.note(text);
    }
}

/// Joins the client socket and CPA's socket after a `101`, byte for byte, until both sides close. With a tap,
/// bytes read from each side are copied to the capture (passive decoding happens in the writer).
async fn tunnel(client: OnUpgrade, upstream: OnUpgrade, tap: Option<Tap>, _drain: DrainGuard) {
    let (client, upstream) = match tokio::try_join!(client, upstream) {
        Ok(pair) => pair,
        Err(error) => {
            debug!(%error, "legacy upgrade did not complete");
            return;
        }
    };
    let mut client = TapIo::new(TokioIo::new(client), tap.clone(), Direction::ClientToServer);
    let mut upstream = TapIo::new(TokioIo::new(upstream), tap, Direction::ServerToClient);
    match tokio::io::copy_bidirectional(&mut client, &mut upstream).await {
        Ok((to_upstream, to_client)) => {
            debug!(to_upstream, to_client, "legacy tunnel closed");
        }
        Err(error) => debug!(%error, "legacy tunnel ended with an error"),
    }
}

/// A JSON error in the OpenAI shape that CPA itself uses (`{"error": {"message", "type", "code"}}`).
fn error_response(
    status: StatusCode,
    retry_after_secs: Option<u32>,
    kind: &str,
    code: &str,
    message: String,
) -> Response<LegacyBody> {
    let body = json!({ "error": { "message": message, "type": kind, "code": code } }).to_string();
    let mut response = Response::new(Either::Right(Full::new(Bytes::from(body))));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    if let Some(secs) = retry_after_secs {
        headers.insert(RETRY_AFTER, HeaderValue::from(secs));
    }
    response
}
