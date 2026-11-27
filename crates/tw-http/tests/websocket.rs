//! WebSocket through `Legacy` (D05 §5 P1/P6): the handshake is forwarded like any request and, after CPA's
//! `101`, both sockets are joined with `copy_bidirectional` without parsing frames.

mod support;

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use support::{FakeUpstream, Proxy, RawConn, closed_port, header};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

fn upgrade_request(host: std::net::SocketAddr) -> String {
    format!(
        "GET /v1/responses HTTP/1.1\r\n\
Host: {host}\r\n\
Connection: Upgrade\r\n\
Upgrade: websocket\r\n\
Sec-WebSocket-Version: 13\r\n\
Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits\r\n\
OpenAI-Beta: responses_websockets=2026-02-06\r\n\
\r\n"
    )
}

const SWITCHING: &str = "HTTP/1.1 101 Switching Protocols\r\n\
Upgrade: websocket\r\n\
Connection: Upgrade\r\n\
Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\
Sec-WebSocket-Extensions: permessage-deflate\r\n\
\r\n";

/// A server frame written by CPA in the same segment as the `101` head.
const EARLY: &[u8] = b"\x81\x05hello";

#[tokio::test]
async fn upgraded_socket_is_tunneled_byte_for_byte() {
    let fake = FakeUpstream::start(|ex| async move {
        let (mut stream, leftover) = ex.conn.into_parts();
        assert!(leftover.is_empty());
        let mut first = SWITCHING.as_bytes().to_vec();
        first.extend_from_slice(EARLY);
        stream.write_all(&first).await.unwrap();
        // Echo until the client half-closes, then say goodbye and close.
        let mut buf = vec![0u8; 8192];
        loop {
            let n = stream.read(&mut buf).await.unwrap();
            if n == 0 {
                break;
            }
            stream.write_all(&buf[..n]).await.unwrap();
        }
        stream.write_all(b"bye").await.unwrap();
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;

    let request = upgrade_request(proxy.addr);
    let mut client = RawConn::connect(proxy.addr).await;
    client.write(request.as_bytes()).await;
    assert_eq!(client.read_head().await, SWITCHING);
    assert_eq!(
        fake.heads(),
        vec![request],
        "handshake must reach CPA byte for byte"
    );
    assert_eq!(
        client.read_exact(EARLY.len()).await,
        EARLY,
        "bytes after the 101 head must not be lost"
    );

    // Arbitrary bytes, not valid WS frames: the tunnel must not parse them.
    let payload: Vec<u8> = (0..64 * 1024u32)
        .map(|i| (i.wrapping_mul(31) % 251) as u8)
        .collect();
    let (mut stream, leftover) = client.into_parts();
    assert!(leftover.is_empty());
    stream.write_all(&payload).await.unwrap();
    let mut echoed = vec![0u8; payload.len()];
    timeout(Duration::from_secs(5), stream.read_exact(&mut echoed))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(echoed, payload);

    stream.shutdown().await.unwrap();
    let mut tail = Vec::new();
    timeout(Duration::from_secs(5), stream.read_to_end(&mut tail))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(tail, b"bye");
    assert_eq!(fake.connections(), 1);
}

#[tokio::test]
async fn handshake_rejected_by_cpa_passes_through() {
    const REJECT: &str = "HTTP/1.1 401 Unauthorized\r\n\
Content-Length: 25\r\n\
Content-Type: application/json\r\n\
Date: Fri, 27 Nov 2026 12:00:00 GMT\r\n\
\r\n";
    const BODY: &[u8] = br#"{"error":"Invalid key"}  "#;
    let fake = FakeUpstream::start(|mut ex| async move {
        ex.conn.write(REJECT.as_bytes()).await;
        ex.conn.write(BODY).await;
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;

    let mut client = RawConn::connect(proxy.addr).await;
    client.write(upgrade_request(proxy.addr).as_bytes()).await;
    let (head, body) = client.read_response().await;
    assert_eq!((head.as_str(), body.as_slice()), (REJECT, BODY));
}

#[tokio::test]
async fn handshake_with_cpa_down_gets_the_limit_response() {
    let proxy = Proxy::to(closed_port()).await;

    let mut client = RawConn::connect(proxy.addr).await;
    client.write(upgrade_request(proxy.addr).as_bytes()).await;
    let (head, _) = client.read_response().await;
    assert!(
        head.starts_with("HTTP/1.1 503 Service Unavailable\r\n"),
        "{head}"
    );
    assert_eq!(header(&head, "retry-after"), Some("5"));
    assert_eq!(header(&head, "upgrade"), None);
}

#[tokio::test]
async fn real_websocket_client_and_server_talk_through_the_proxy() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
        while let Some(Ok(message)) = ws.next().await {
            if message.is_text() || message.is_binary() {
                ws.send(message).await.unwrap();
            }
        }
    });
    let proxy = Proxy::to(upstream).await;

    let (mut ws, response) =
        tokio_tungstenite::connect_async(format!("ws://{}/v1/responses", proxy.addr))
            .await
            .unwrap();
    assert_eq!(response.status(), 101);
    let create = Message::text(r#"{"type":"response.create","model":"claude-sonnet"}"#);
    ws.send(create.clone()).await.unwrap();
    assert_eq!(ws.next().await.unwrap().unwrap(), create);
    let binary = Message::binary(vec![0u8, 1, 2, 254, 255]);
    ws.send(binary.clone()).await.unwrap();
    assert_eq!(ws.next().await.unwrap().unwrap(), binary);

    ws.close(None).await.unwrap();
    while let Some(Ok(_)) = ws.next().await {}
    timeout(Duration::from_secs(5), server)
        .await
        .unwrap()
        .unwrap();
}
