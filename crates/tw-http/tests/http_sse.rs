//! `Legacy` HTTP and SSE passthrough against a fake CPA (D01 §A4: byte-faithful, headers kept, no buffering,
//! no retry of responses; D05 C2: client gone ⇒ upstream closed).

mod support;

use std::sync::Arc;
use std::time::Duration;

use support::{FakeUpstream, Proxy, RawConn, header};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio::time::{Instant, sleep, timeout};

/// What CPA (Go) writes: canonical-case headers, sorted, with `Date`.
const JSON_HEAD: &str = "HTTP/1.1 200 OK\r\n\
Content-Length: 40\r\n\
Content-Type: application/json; charset=utf-8\r\n\
Date: Fri, 27 Nov 2026 12:00:00 GMT\r\n\
X-Cpa-Request-Id: Req-AbC123\r\n\
x-lowercase-from-upstream: kept\r\n\
\r\n";
const JSON_BODY: &[u8] = br#"{"id":"chatcmpl-1","object":"chat.ok"}  "#;

#[tokio::test]
async fn request_and_response_are_forwarded_byte_for_byte() {
    assert_eq!(JSON_BODY.len(), 40);
    let fake = FakeUpstream::start(|mut ex| async move {
        let body = ex.read_body().await;
        assert_eq!(body, br#"{"model":"gpt-x","stream":false}"#);
        ex.conn.write(JSON_HEAD.as_bytes()).await;
        ex.conn.write(JSON_BODY).await;
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;

    let request_head = format!(
        "POST /v1/chat/completions?trace=1 HTTP/1.1\r\n\
Host: {}\r\n\
Authorization: {}\r\n\
Content-Type: application/json\r\n\
X-Mixed-Case-Header: Keep-Me\r\n\
x-stainless-lang: js\r\n\
Content-Length: 32\r\n\
\r\n",
        proxy.addr,
        // Synthetic credential, assembled at runtime; Legacy forwards it untouched.
        concat!("Bear", "er test-only-not-a-key"),
    );
    let mut client = RawConn::connect(proxy.addr).await;
    client.write(request_head.as_bytes()).await;
    client.write(br#"{"model":"gpt-x","stream":false}"#).await;
    let (head, body) = client.read_response().await;

    assert_eq!(
        head, JSON_HEAD,
        "response head must be CPA's, byte for byte"
    );
    assert_eq!(body, JSON_BODY);
    assert_eq!(
        fake.heads(),
        vec![request_head.clone()],
        "request head must reach CPA byte for byte"
    );

    // Keep-alive on the client side still works; every request is one fresh connection to CPA.
    client.write(request_head.as_bytes()).await;
    client.write(br#"{"model":"gpt-x","stream":false}"#).await;
    let (head, body) = client.read_response().await;
    assert_eq!((head.as_str(), body.as_slice()), (JSON_HEAD, JSON_BODY));
    assert_eq!(fake.connections(), 2);
}

#[tokio::test]
async fn absolute_form_target_goes_to_cpa_in_origin_form() {
    let fake = FakeUpstream::start(|mut ex| async move {
        ex.conn.write(b"HTTP/1.1 204 No Content\r\n\r\n").await;
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;

    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(
            format!(
                "GET http://{0}/v1/models?x=1 HTTP/1.1\r\nHost: {0}\r\n\r\n",
                proxy.addr
            )
            .as_bytes(),
        )
        .await;
    let head = client.read_head().await;
    assert!(head.starts_with("HTTP/1.1 204 No Content\r\n"), "{head}");
    assert!(
        fake.heads()[0].starts_with("GET /v1/models?x=1 HTTP/1.1\r\n"),
        "{:?}",
        fake.heads()
    );
}

#[tokio::test]
async fn upstream_errors_pass_through_untouched_and_are_not_retried() {
    const HEAD: &str = "HTTP/1.1 429 Too Many Requests\r\n\
Content-Length: 57\r\n\
Content-Type: application/json\r\n\
Date: Fri, 27 Nov 2026 12:00:00 GMT\r\n\
Retry-After: 7\r\n\
\r\n";
    const BODY: &[u8] = br#"{"error":{"message":"quota","type":"rate_limit_error"}}  "#;
    assert_eq!(BODY.len(), 57);
    let fake = FakeUpstream::start(|mut ex| async move {
        ex.conn.write(HEAD.as_bytes()).await;
        ex.conn.write(BODY).await;
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;

    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(format!("GET /v1/models HTTP/1.1\r\nHost: {}\r\n\r\n", proxy.addr).as_bytes())
        .await;
    let (head, body) = client.read_response().await;
    assert_eq!((head.as_str(), body.as_slice()), (HEAD, BODY));
    sleep(Duration::from_millis(200)).await;
    assert_eq!(
        fake.connections(),
        1,
        "CPA's answer must not trigger a retry"
    );
}

const SSE_HEAD: &str = "HTTP/1.1 200 OK\r\n\
Cache-Control: no-cache\r\n\
Connection: keep-alive\r\n\
Content-Type: text/event-stream\r\n\
Date: Fri, 27 Nov 2026 12:00:00 GMT\r\n\
Transfer-Encoding: chunked\r\n\
\r\n";

/// Raw SSE pieces as CPA writes them: an event split over two writes, a keep-alive comment, CRLF line ends
/// and non-ASCII text. Each piece is one chunk on the wire.
const SSE_PIECES: &[&str] = &[
    "data: {\"choices\":[{\"delta\":{\"content\":\"Hola\"}}]}\n\n",
    ": keep-alive\n\n",
    "event: message\r\ndata: {\"delta\":\"año ✓ \\u00e9\"}\r\n\r\n",
    "data: {\"delta\":\"split-",
    "event\"}\n\n",
    "data: [DONE]\n\n",
];

fn chunk(data: &[u8]) -> Vec<u8> {
    let mut out = format!("{:x}\r\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\r\n");
    out
}

#[tokio::test]
async fn sse_is_streamed_without_buffering_and_byte_identical() {
    // Lock-step: CPA writes piece i only after the client has read pieces 0..i through the proxy. Any
    // buffering in the proxy deadlocks this and the read times out.
    let (ack_tx, ack_rx) = mpsc::channel::<()>(1);
    let ack_rx = Arc::new(Mutex::new(Some(ack_rx)));
    let fake = FakeUpstream::start(move |mut ex| {
        let ack_rx = ack_rx.clone();
        async move {
            let mut acks = ack_rx.lock().await.take().expect("one SSE request");
            ex.conn.write(SSE_HEAD.as_bytes()).await;
            for piece in SSE_PIECES {
                ex.conn.write(&chunk(piece.as_bytes())).await;
                acks.recv().await.expect("client ack");
            }
            ex.conn.write(b"0\r\n\r\n").await;
        }
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;

    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(
            format!(
                "POST /v1/chat/completions HTTP/1.1\r\nHost: {}\r\nAccept: text/event-stream\r\nContent-Length: 2\r\n\r\n{{}}",
                proxy.addr
            )
            .as_bytes(),
        )
        .await;
    let head = client.read_head().await;
    assert_eq!(head, SSE_HEAD);

    let mut received = Vec::new();
    let mut expected = Vec::new();
    for piece in SSE_PIECES {
        expected.extend_from_slice(piece.as_bytes());
        let missing = expected.len() - received.len();
        received.extend(client.read_chunked_at_least(missing).await);
        assert_eq!(received, expected, "stream bytes differ from CPA's");
        ack_tx.send(()).await.unwrap();
    }
    assert_eq!(
        client.read_chunk().await,
        None,
        "stream must end with CPA's last chunk"
    );
    assert_eq!(fake.connections(), 1);
}

#[tokio::test]
async fn request_body_is_streamed_to_cpa_without_buffering() {
    let (first_seen_tx, first_seen_rx) = oneshot::channel::<()>();
    let first_seen_tx = Arc::new(Mutex::new(Some(first_seen_tx)));
    let fake = FakeUpstream::start(move |mut ex| {
        let first_seen_tx = first_seen_tx.clone();
        async move {
            assert_eq!(header(&ex.head, "transfer-encoding"), Some("chunked"));
            let first = ex.conn.read_chunked_at_least(6).await;
            assert_eq!(first, b"first-");
            first_seen_tx.lock().await.take().unwrap().send(()).unwrap();
            let rest = ex.conn.read_chunked_body().await;
            assert_eq!(rest, b"second");
            ex.conn
                .write(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .await;
        }
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;

    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(
            format!(
                "POST /v1/responses HTTP/1.1\r\nHost: {}\r\nTransfer-Encoding: chunked\r\n\r\n",
                proxy.addr
            )
            .as_bytes(),
        )
        .await;
    client.write(&chunk(b"first-")).await;
    timeout(Duration::from_secs(5), first_seen_rx)
        .await
        .expect("CPA must see the first chunk before the body ends")
        .unwrap();
    client.write(&chunk(b"second")).await;
    client.write(b"0\r\n\r\n").await;
    let (head, body) = client.read_response().await;
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n"));
    assert_eq!(body, b"ok");
}

#[tokio::test]
async fn client_leaving_mid_stream_closes_the_upstream() {
    let (closed_tx, closed_rx) = oneshot::channel::<Instant>();
    let closed_tx = Arc::new(Mutex::new(Some(closed_tx)));
    let fake = FakeUpstream::start(move |mut ex| {
        let closed_tx = closed_tx.clone();
        async move {
            ex.conn.write(SSE_HEAD.as_bytes()).await;
            ex.conn.write(&chunk(b"data: first\n\n")).await;
            let (stream, _) = ex.conn.into_parts();
            let (mut read, mut write) = stream.into_split();
            let mut tick = tokio::time::interval(Duration::from_millis(10));
            let mut scratch = [0u8; 64];
            loop {
                tokio::select! {
                    read = read.read(&mut scratch) => {
                        if matches!(read, Ok(0) | Err(_)) { break; }
                    }
                    _ = tick.tick() => {
                        if write.write_all(&chunk(b": tick\n\n")).await.is_err() { break; }
                    }
                }
            }
            let _ = closed_tx.lock().await.take().unwrap().send(Instant::now());
        }
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;

    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(format!("GET /v1/stream HTTP/1.1\r\nHost: {}\r\n\r\n", proxy.addr).as_bytes())
        .await;
    assert_eq!(client.read_head().await, SSE_HEAD);
    assert_eq!(client.read_chunked_at_least(13).await, b"data: first\n\n");
    let left_at = Instant::now();
    drop(client);

    let closed_at = timeout(Duration::from_secs(2), closed_rx)
        .await
        .expect("CPA's connection must close when the client leaves")
        .unwrap();
    let delay = closed_at.saturating_duration_since(left_at);
    eprintln!("upstream closed {delay:?} after the client left");
    // D05 C2 proposes ≤ 50 ms in the real pipeline; loopback is far below. Loose bound against CI noise.
    assert!(
        delay < Duration::from_millis(500),
        "upstream closed after {delay:?}"
    );
}

#[tokio::test]
async fn shutdown_stops_accepting_and_drains_the_stream_in_flight() {
    let (go_tx, go_rx) = oneshot::channel::<()>();
    let go_rx = Arc::new(Mutex::new(Some(go_rx)));
    let fake = FakeUpstream::start(move |mut ex| {
        let go_rx = go_rx.clone();
        async move {
            ex.conn.write(SSE_HEAD.as_bytes()).await;
            ex.conn.write(&chunk(b"data: before\n\n")).await;
            let go = go_rx.lock().await.take().unwrap();
            go.await.unwrap();
            ex.conn.write(&chunk(b"data: after\n\n")).await;
            ex.conn.write(b"0\r\n\r\n").await;
        }
    })
    .await;
    let mut proxy = Proxy::to(fake.addr).await;

    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(format!("GET /v1/stream HTTP/1.1\r\nHost: {}\r\n\r\n", proxy.addr).as_bytes())
        .await;
    assert_eq!(client.read_head().await, SSE_HEAD);
    assert_eq!(client.read_chunked_at_least(14).await, b"data: before\n\n");

    proxy.shutdown();
    let deadline = Instant::now() + Duration::from_secs(2);
    while tokio::net::TcpStream::connect(proxy.addr).await.is_ok() {
        assert!(
            Instant::now() < deadline,
            "listener still accepting after shutdown"
        );
        sleep(Duration::from_millis(20)).await;
    }
    assert!(
        !proxy.task.is_finished(),
        "shutdown must wait for the stream in flight"
    );

    go_tx.send(()).unwrap();
    assert_eq!(client.read_chunked_body().await, b"data: after\n\n");
    timeout(Duration::from_secs(2), &mut proxy.task)
        .await
        .expect("serve returns once drained")
        .unwrap()
        .unwrap();
}
