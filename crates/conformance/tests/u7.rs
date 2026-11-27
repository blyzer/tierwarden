//! U7 (D01 F0 gate): tierwarden answers `503` and `429` with `Retry-After`, both when CPA stays unreachable
//! and in `--inject-limit` mode, so omp's `model_change reason=fallback` can be counted live.

#[path = "../../tw-http/tests/support/mod.rs"]
mod support;

use std::time::Duration;

use serde_json::Value;
use support::{FAST_RETRY, FakeUpstream, Proxy, RawConn, closed_port, header};
use tokio::time::Instant;
use tw_http::{LegacyExecutor, LimitResponse};
use tw_upstream::LegacyUpstream;

async fn get(proxy: &Proxy) -> (String, Vec<u8>, Duration) {
    let started = Instant::now();
    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(b"POST /v1/chat/completions HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n{}")
        .await;
    let (head, body) = client.read_response().await;
    (head, body, started.elapsed())
}

fn code(body: &[u8]) -> String {
    let json: Value = serde_json::from_slice(body).unwrap();
    json["error"]["code"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn u7_cpa_unreachable_gets_503_and_429_with_retry_after() {
    for (status, line) in [
        (503, "HTTP/1.1 503 Service Unavailable\r\n"),
        (429, "HTTP/1.1 429 Too Many Requests\r\n"),
    ] {
        let limit = LimitResponse::new(status, 5).unwrap();
        let proxy = Proxy::start(closed_port(), FAST_RETRY, limit).await;
        let (head, body, elapsed) = get(&proxy).await;
        assert!(head.starts_with(line), "{head}");
        assert_eq!(header(&head, "retry-after"), Some("5"));
        assert_eq!(code(&body), "legacy_upstream_unavailable");
        assert!(
            elapsed <= FAST_RETRY.budget + Duration::from_millis(500),
            "{elapsed:?}"
        );
        eprintln!("U7 unreachable: {status} + Retry-After after {elapsed:?}");
    }
}

#[tokio::test]
async fn u7_inject_mode_answers_at_once_and_never_contacts_cpa() {
    for (status, retry_after) in [(503u16, 5u32), (429, 2)] {
        let fake = FakeUpstream::start(|mut ex| async move {
            ex.conn
                .write(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .await;
        })
        .await;
        let executor = LegacyExecutor::new(
            LegacyUpstream::new(fake.addr).with_retry(FAST_RETRY),
            LimitResponse::new(status, retry_after).unwrap(),
        )
        .with_inject_limit(true);
        let proxy = Proxy::with_executor(executor).await;
        let (head, body, elapsed) = get(&proxy).await;
        assert!(head.starts_with(&format!("HTTP/1.1 {status} ")), "{head}");
        assert_eq!(
            header(&head, "retry-after"),
            Some(retry_after.to_string().as_str())
        );
        assert_eq!(code(&body), "tierwarden_injected_limit");
        // D01 §A4 «fallo rápido»: ≤ 1 s.
        assert!(elapsed < Duration::from_secs(1), "{elapsed:?}");
        assert_eq!(fake.connections(), 0, "inject mode must not reach CPA");
        eprintln!("U7 inject: {status} + Retry-After: {retry_after} in {elapsed:?}");
    }
}
