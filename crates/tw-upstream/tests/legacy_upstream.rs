//! Class L retry contract of `LegacyUpstream` (D05 §5 P6, §9.2) against raw fake upstreams.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bytes::Bytes;
use http::Request;
use http_body_util::{BodyExt, Empty};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, sleep, timeout};
use tw_upstream::{ConnectRetry, LegacyUpstream, NotSent, SendError};

/// A loopback port nobody listens on (bound, then released).
fn closed_port() -> SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap()
}

fn get(addr: SocketAddr) -> Request<Empty<Bytes>> {
    Request::get("/v1/models")
        .header("Host", addr.to_string())
        .body(Empty::new())
        .unwrap()
}

/// Reads the request head (the fakes below only receive bodiless GETs).
async fn read_head(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        let n = timeout(Duration::from_secs(5), stream.read(&mut byte))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(n, 1, "EOF before the end of the request head");
        head.push(byte[0]);
    }
    head
}

/// Accepts forever, counting connections; each one gets `respond` after its request head (or is closed when
/// `respond` is `None`).
async fn counting_upstream(respond: Option<&'static [u8]>) -> (SocketAddr, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let accepted = Arc::new(AtomicUsize::new(0));
    let counter = accepted.clone();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            counter.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async move {
                read_head(&mut stream).await;
                if let Some(response) = respond {
                    stream.write_all(response).await.unwrap();
                    sleep(Duration::from_secs(1)).await;
                }
            });
        }
    });
    (addr, accepted)
}

#[tokio::test]
async fn refused_connection_is_retried_within_the_budget_then_reported_unavailable() {
    let addr = closed_port();
    let retry = ConnectRetry {
        interval: Duration::from_millis(50),
        budget: Duration::from_millis(400),
    };
    let upstream = LegacyUpstream::new(addr).with_retry(retry);

    let started = Instant::now();
    let error = upstream.send(get(addr)).await.unwrap_err();
    let elapsed = started.elapsed();

    match error {
        SendError::Unavailable {
            attempts,
            last: NotSent::Connect(cause),
        } => {
            assert_eq!(cause.kind(), io::ErrorKind::ConnectionRefused);
            // Attempts at 0, 50, ..., 350 ms; the one at 400 ms would start past the budget.
            assert!((5..=8).contains(&attempts), "attempts = {attempts}");
        }
        other => panic!("expected Unavailable after refused connects, got {other:?}"),
    }
    assert!(
        elapsed >= Duration::from_millis(300),
        "gave up too early: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_millis(400 + 300),
        "went past the budget: {elapsed:?}"
    );
}

#[tokio::test]
async fn upstream_coming_back_within_the_budget_serves_the_request_once() {
    let addr = closed_port();
    let upstream = LegacyUpstream::new(addr).with_retry(ConnectRetry {
        interval: Duration::from_millis(50),
        budget: Duration::from_secs(3),
    });
    let server = tokio::spawn(async move {
        sleep(Duration::from_millis(300)).await;
        let listener = TcpListener::bind(addr).await.unwrap();
        let (mut stream, _) = listener.accept().await.unwrap();
        let head = read_head(&mut stream).await;
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
            .await
            .unwrap();
        let another = timeout(Duration::from_millis(300), listener.accept())
            .await
            .is_ok();
        (head, another)
    });

    let started = Instant::now();
    let response = upstream.send(get(addr)).await.unwrap();
    assert!(started.elapsed() >= Duration::from_millis(250));
    assert_eq!(response.status(), 200);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&body[..], b"ok");

    let (head, another) = server.await.unwrap();
    assert!(head.starts_with(b"GET /v1/models HTTP/1.1\r\n"));
    assert!(!another, "the upstream saw a second attempt");
}

#[tokio::test]
async fn request_written_then_connection_closed_is_not_retried() {
    let (addr, accepted) = counting_upstream(None).await;
    let upstream = LegacyUpstream::new(addr).with_retry(ConnectRetry {
        interval: Duration::from_millis(20),
        budget: Duration::from_secs(2),
    });

    let error = upstream.send(get(addr)).await.unwrap_err();
    assert!(matches!(error, SendError::Failed(_)), "got {error:?}");
    sleep(Duration::from_millis(200)).await;
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn upstream_error_response_is_returned_and_not_retried() {
    let (addr, accepted) = counting_upstream(Some(
        b"HTTP/1.1 503 Service Unavailable\r\nRetry-After: 7\r\nContent-Length: 0\r\n\r\n",
    ))
    .await;
    let upstream = LegacyUpstream::new(addr).with_retry(ConnectRetry {
        interval: Duration::from_millis(20),
        budget: Duration::from_secs(2),
    });

    let response = upstream.send(get(addr)).await.unwrap();
    assert_eq!(response.status(), 503);
    assert_eq!(response.headers()["retry-after"], "7");
    sleep(Duration::from_millis(200)).await;
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}
