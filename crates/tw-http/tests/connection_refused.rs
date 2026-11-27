//! CPA unreachable (D01 §A4 «Visibilidad y reinicios», D05 §9.2): bounded reconnection, then the limit
//! response with `Retry-After`; a request already sent is never retried.

mod support;

use std::time::Duration;

use serde_json::Value;
use support::{FAST_RETRY, FakeUpstream, Proxy, RawConn, closed_port, header};
use tokio::time::{Instant, sleep};
use tw_http::LimitResponse;
use tw_upstream::ConnectRetry;

async fn get(proxy: &Proxy, path: &str) -> (String, Vec<u8>) {
    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(format!("GET {path} HTTP/1.1\r\nHost: {}\r\n\r\n", proxy.addr).as_bytes())
        .await;
    client.read_response().await
}

fn error_code(body: &[u8]) -> String {
    let json: Value = serde_json::from_slice(body).expect("JSON error body");
    json["error"]["code"]
        .as_str()
        .expect("error.code")
        .to_owned()
}

#[tokio::test]
async fn cpa_down_gets_503_with_retry_after_once_the_budget_is_spent() {
    let proxy = Proxy::to(closed_port()).await;

    let started = Instant::now();
    let (head, body) = get(&proxy, "/v1/models").await;
    let elapsed = started.elapsed();

    assert!(
        head.starts_with("HTTP/1.1 503 Service Unavailable\r\n"),
        "{head}"
    );
    assert_eq!(header(&head, "retry-after"), Some("5"));
    assert_eq!(header(&head, "content-type"), Some("application/json"));
    assert_eq!(error_code(&body), "legacy_upstream_unavailable");
    let budget = FAST_RETRY.budget;
    assert!(
        elapsed >= budget - FAST_RETRY.interval * 2,
        "answered before retrying: {elapsed:?}"
    );
    assert!(
        elapsed < budget + Duration::from_millis(500),
        "went past the budget: {elapsed:?}"
    );
}

#[tokio::test]
async fn limit_status_can_be_429_for_u7() {
    let limit = LimitResponse::new(429, 3).unwrap();
    let proxy = Proxy::start(closed_port(), FAST_RETRY, limit).await;

    let (head, body) = get(&proxy, "/v1/chat/completions").await;
    assert!(
        head.starts_with("HTTP/1.1 429 Too Many Requests\r\n"),
        "{head}"
    );
    assert_eq!(header(&head, "retry-after"), Some("3"));
    assert_eq!(error_code(&body), "legacy_upstream_unavailable");
}

#[test]
fn limit_status_other_than_503_or_429_is_rejected() {
    assert!(LimitResponse::new(500, 5).is_err());
    assert!(LimitResponse::new(200, 5).is_err());
}

#[tokio::test]
async fn cpa_restart_within_the_budget_is_invisible_to_the_client() {
    let addr = closed_port();
    let retry = ConnectRetry {
        interval: Duration::from_millis(50),
        budget: Duration::from_secs(3),
    };
    let proxy = Proxy::start(addr, retry, LimitResponse::default()).await;
    let restart = tokio::spawn(async move {
        sleep(Duration::from_millis(400)).await;
        FakeUpstream::start_on(addr, |mut ex| async move {
            ex.conn
                .write(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .await;
        })
        .await
    });

    let (head, body) = get(&proxy, "/v1/models").await;
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
    assert_eq!(body, b"ok");
    let fake = restart.await.unwrap();
    assert_eq!(fake.connections(), 1, "exactly one attempt reaches CPA");
}

#[tokio::test]
async fn request_sent_then_cpa_dies_is_502_and_not_retried() {
    let fake = FakeUpstream::start(|mut ex| async move {
        let _ = ex.read_body().await;
        // CPA dies after reading the request: nothing comes back.
        drop(ex);
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;

    let (head, body) = get(&proxy, "/v1/chat/completions").await;
    assert!(head.starts_with("HTTP/1.1 502 Bad Gateway\r\n"), "{head}");
    assert_eq!(header(&head, "retry-after"), None);
    assert_eq!(error_code(&body), "legacy_upstream_failed");
    sleep(FAST_RETRY.interval * 4).await;
    assert_eq!(fake.connections(), 1, "a sent request must not be retried");
}
