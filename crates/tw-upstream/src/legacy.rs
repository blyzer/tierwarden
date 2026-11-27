//! The `Legacy` connection to CPA.
//!
//! Raw hyper HTTP/1 client connections (D05 §5 P1): no parsing of bodies, upgrades enabled so a WebSocket
//! socket can be tunneled byte for byte by the caller. Header case is preserved in both directions so what
//! CPA writes is what the client reads. A plain HTTP exchange hands its connection back to a small idle pool
//! once CPA's response has been read to the end and did not say `Connection: close` (at most [`LegacyUpstream::MAX_IDLE`] connections, each idle
//! at most [`LegacyUpstream::IDLE_TIMEOUT`]); upgrades never use or join the pool.
//!
//! Retry contract (class L, D05 §5 P6 and §9.2): CPA's responses are never retried (CPA already retries
//! 3 times). Only an attempt that ended **before the request was sent** (connection refused, connect
//! failure, connection closed before hyper dispatched the request) is retried, every
//! [`ConnectRetry::interval`], and no attempt starts later than [`ConnectRetry::budget`] after the
//! first one. When the budget runs out the caller gets [`SendError::Unavailable`] and answers with the
//! limit response of D01 (`503`/`429` with `Retry-After`). An idle connection that CPA closed before the
//! request went out is dropped and the request moves to the next one, or to a new connection, at once.

use std::any::Any;
use std::error::Error as StdError;
use std::fmt;
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use http::{Request, Response};
use hyper::body::{Body, Incoming};
use hyper::client::conn::http1::{self, SendRequest};
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;
use tokio::time::{Instant, sleep, timeout};
use tracing::{debug, info};

/// Bounded retry of the connection to CPA. The defaults are the values proposed in D05 §5 P6, to be
/// calibrated with the CPA restarts recorded in F0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConnectRetry {
    /// Pause between two attempts.
    pub interval: Duration,
    /// No attempt starts later than this after the first one.
    pub budget: Duration,
}

impl Default for ConnectRetry {
    fn default() -> Self {
        Self {
            interval: Duration::from_millis(250),
            budget: Duration::from_secs(5),
        }
    }
}

/// Why an attempt ended before the request reached CPA. Every variant is safe to retry: CPA saw nothing.
#[derive(Debug, thiserror::Error)]
pub enum NotSent {
    /// TCP connect failed (refused while CPA restarts, reset, unreachable...).
    #[error("connect failed: {0}")]
    Connect(#[source] io::Error),
    /// TCP connect did not finish in time.
    #[error("connect timed out after {0:?}")]
    ConnectTimeout(Duration),
    /// The connection closed before hyper wrote the request.
    #[error("connection closed before the request was sent: {0}")]
    Closed(#[source] hyper::Error),
}

/// Outcome of [`LegacyUpstream::send`] when no response came back.
#[derive(Debug, thiserror::Error)]
pub enum SendError {
    /// No attempt put the request on a connection and the retry budget is spent. Nothing reached CPA.
    #[error("legacy upstream unavailable after {attempts} attempt(s): {last}")]
    Unavailable {
        /// Attempts made, the first one included.
        attempts: u32,
        /// Why the last attempt failed.
        #[source]
        last: NotSent,
    },
    /// The request was (or may have been) written and the exchange failed. Never retried: CPA may have
    /// acted on it.
    #[error("legacy upstream failed after the request was sent: {0}")]
    Failed(#[source] hyper::Error),
}

/// Client of the CPA instance served as `Legacy` (`127.0.0.1:8317` in production).
#[derive(Clone, Debug)]
pub struct LegacyUpstream {
    addr: SocketAddr,
    retry: ConnectRetry,
    connect_timeout: Duration,
    idle: Arc<Idle>,
}

/// Idle keep-alive connections, newest last. Senders are stored type-erased because `send` is generic over
/// the request body; one upstream only ever sees one body type, and a mismatch is simply dropped.
#[derive(Default)]
struct Idle(Mutex<Vec<(Instant, Box<dyn Any + Send>)>>);

impl fmt::Debug for Idle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let idle = self.0.lock().map_or(0, |idle| idle.len());
        f.debug_struct("Idle").field("connections", &idle).finish()
    }
}

/// Result of one attempt; `NotSent` hands the untouched request back for the next attempt (boxed: it is the
/// failure path only).
enum Attempt<B> {
    NotSent(Box<Request<B>>, NotSent),
    Sent(hyper::Error),
}

impl LegacyUpstream {
    /// TCP connect deadline of one attempt (D05 §5 P6: «conexión 10 s»).
    pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
    /// Idle connections kept for reuse (peak of 7-8 requests in flight, D05 blanco).
    pub const MAX_IDLE: usize = 16;
    /// An idle connection older than this is closed instead of reused.
    pub const IDLE_TIMEOUT: Duration = Duration::from_secs(30);

    /// Client of the CPA listening on `addr`, with the default retry and connect timeout.
    pub fn new(addr: SocketAddr) -> Self {
        Self {
            addr,
            retry: ConnectRetry::default(),
            connect_timeout: Self::DEFAULT_CONNECT_TIMEOUT,
            idle: Arc::default(),
        }
    }

    /// Replaces the connection retry policy.
    #[must_use]
    pub fn with_retry(mut self, retry: ConnectRetry) -> Self {
        self.retry = retry;
        self
    }

    /// Replaces the TCP connect deadline of each attempt.
    #[must_use]
    pub fn with_connect_timeout(mut self, connect_timeout: Duration) -> Self {
        self.connect_timeout = connect_timeout;
        self
    }

    /// Address of CPA.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Connection retry policy.
    pub fn retry(&self) -> ConnectRetry {
        self.retry
    }

    /// Sends `req` to CPA as is and returns CPA's response head with its body still streaming.
    ///
    /// The request must be in origin form (`/path?query`); headers, header case and body go out untouched.
    /// For a `101 Switching Protocols` answer, `hyper::upgrade::on(&mut response)` yields the raw socket.
    pub async fn send<B>(&self, mut req: Request<B>) -> Result<Response<Incoming>, SendError>
    where
        B: Body + Send + 'static,
        B::Data: Send,
        B::Error: Into<Box<dyn StdError + Send + Sync>>,
    {
        let deadline = Instant::now() + self.retry.budget;
        let mut attempts = 0u32;
        loop {
            attempts += 1;
            match self.attempt(req).await {
                Ok(response) => {
                    if attempts > 1 {
                        info!(attempts, upstream = %self.addr, "legacy upstream reachable again");
                    }
                    return Ok(response);
                }
                Err(Attempt::Sent(error)) => return Err(SendError::Failed(error)),
                Err(Attempt::NotSent(back, cause)) => {
                    if Instant::now() + self.retry.interval > deadline {
                        return Err(SendError::Unavailable {
                            attempts,
                            last: cause,
                        });
                    }
                    debug!(attempt = attempts, upstream = %self.addr, %cause, "legacy upstream not reachable; retrying");
                    req = *back;
                    sleep(self.retry.interval).await;
                }
            }
        }
    }

    async fn attempt<B>(&self, mut req: Request<B>) -> Result<Response<Incoming>, Attempt<B>>
    where
        B: Body + Send + 'static,
        B::Data: Send,
        B::Error: Into<Box<dyn StdError + Send + Sync>>,
    {
        let upgrade = req.headers().contains_key(http::header::UPGRADE);
        if !upgrade {
            while let Some(sender) = self.take_idle::<B>() {
                match self.exchange(sender, req, false).await {
                    // CPA closed it while idle and saw nothing: next idle connection, or a new one.
                    Err(Attempt::NotSent(back, cause)) => {
                        debug!(%cause, "idle legacy upstream connection was closed; not reused");
                        req = *back;
                    }
                    done => return done,
                }
            }
        }
        let stream = match timeout(self.connect_timeout, TcpStream::connect(self.addr)).await {
            Ok(Ok(stream)) => stream,
            Ok(Err(error)) => return Err(Attempt::NotSent(Box::new(req), NotSent::Connect(error))),
            Err(_) => {
                return Err(Attempt::NotSent(
                    Box::new(req),
                    NotSent::ConnectTimeout(self.connect_timeout),
                ));
            }
        };
        // SSE events are small writes: Nagle would hold them back (TTFT +≤5 ms p95, D01 F0).
        if let Err(error) = stream.set_nodelay(true) {
            debug!(%error, "could not set TCP_NODELAY on the legacy upstream socket");
        }
        let handshake = http1::Builder::new()
            .preserve_header_case(true)
            .handshake(TokioIo::new(stream))
            .await;
        let (sender, connection) = match handshake {
            Ok(pair) => pair,
            Err(error) => return Err(Attempt::NotSent(Box::new(req), NotSent::Closed(error))),
        };
        tokio::spawn(async move {
            if let Err(error) = connection.with_upgrades().await {
                debug!(%error, "legacy upstream connection ended with an error");
            }
        });
        self.exchange(sender, req, upgrade).await
    }

    /// Sends `req` on `sender`; a plain HTTP exchange gives the connection back to the idle pool once its
    /// response has been read to the end.
    async fn exchange<B>(
        &self,
        mut sender: SendRequest<B>,
        req: Request<B>,
        upgrade: bool,
    ) -> Result<Response<Incoming>, Attempt<B>>
    where
        B: Body + Send + 'static,
        B::Data: Send,
        B::Error: Into<Box<dyn StdError + Send + Sync>>,
    {
        if let Err(error) = sender.ready().await {
            return Err(Attempt::NotSent(Box::new(req), NotSent::Closed(error)));
        }
        match sender.try_send_request(req).await {
            Ok(response) => {
                let closes = response
                    .headers()
                    .get_all(http::header::CONNECTION)
                    .iter()
                    .filter_map(|value| value.to_str().ok())
                    .flat_map(|value| value.split(','))
                    .any(|token| token.trim().eq_ignore_ascii_case("close"));
                // Never pooled: upgrades, and connections CPA announced it will close.
                if !upgrade && !closes && response.status() != http::StatusCode::SWITCHING_PROTOCOLS
                {
                    let idle = self.idle.clone();
                    tokio::spawn(async move {
                        // Ready again only after CPA's response was read to the end on a connection kept open.
                        if sender.ready().await.is_ok() {
                            let mut idle = idle.0.lock().unwrap_or_else(|e| e.into_inner());
                            if idle.len() < Self::MAX_IDLE {
                                idle.push((Instant::now(), Box::new(sender)));
                            }
                        }
                    });
                }
                Ok(response)
            }
            Err(mut error) => match error.take_message() {
                Some(req) => Err(Attempt::NotSent(
                    Box::new(req),
                    NotSent::Closed(error.into_error()),
                )),
                None => Err(Attempt::Sent(error.into_error())),
            },
        }
    }

    /// The newest idle connection that is still open and young enough; older or closed ones are dropped.
    fn take_idle<B: Send + 'static>(&self) -> Option<SendRequest<B>> {
        let mut idle = self.idle.0.lock().unwrap_or_else(|e| e.into_inner());
        while let Some((since, sender)) = idle.pop() {
            if since.elapsed() > Self::IDLE_TIMEOUT {
                continue;
            }
            if let Ok(sender) = sender.downcast::<SendRequest<B>>()
                && sender.is_ready()
            {
                return Some(*sender);
            }
        }
        None
    }
}
