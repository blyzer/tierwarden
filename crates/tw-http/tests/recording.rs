//! G12 through the proxy (D01 §A4, D05 §5 P11, §9.5): exchanges are captured, and no credential reaches disk:
//! not from headers, query, request or SSE bodies, nor from masked and `permessage-deflate` WebSocket frames.

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use base64::Engine;
use serde_json::Value;
use support::{FakeUpstream, Proxy, RawConn};
use tw_record::Recorder;
use tw_record::ws::{Deflater, encode_frame, opcode};

const KEY: &str = concat!("sk-", "proj-LIVEKEYshouldNEVERbeWRITTEN0");
const JWT: &str = concat!(
    "eyJ",
    "hbGciOiJSUzI1NiJ9.eyJzdWIiOiJvbXAifQ.c2lnbmF0dXJlX3NlY3JldA"
);
const ACCOUNT: &str = "acct-0f9e8d7c-account-id";
const COOKIE: &str = "cf_session=opaque-cookie-value-123";
const PLAIN_FIELD: &str = "plain-value-behind-a-credential-key";
const SECRETS: &[&str] = &[
    KEY,
    JWT,
    ACCOUNT,
    COOKIE,
    PLAIN_FIELD,
    "LIVEKEY",
    "c2lnbmF0dXJlX3NlY3JldA",
];

/// Every capture file once all have their `end` record (`expected` files).
async fn captures(dir: &Path, expected: usize) -> Vec<(std::path::PathBuf, String)> {
    for _ in 0..300 {
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        let contents: Vec<String> = files
            .iter()
            .map(|f| std::fs::read_to_string(f).unwrap())
            .collect();
        if files.len() == expected && contents.iter().all(|c| c.contains("\"k\":\"end\"")) {
            return files.into_iter().zip(contents).collect();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("captures never finished");
}

/// Fails if a secret appears anywhere: raw text, or inside base64 payloads once decoded.
fn assert_no_secret(file: &Path, content: &str) {
    let mut haystacks = vec![content.as_bytes().to_vec()];
    for line in content.lines() {
        let record: Value = serde_json::from_str(line).unwrap();
        if let Some(b64) = record["b64"].as_str() {
            haystacks.push(
                base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .unwrap(),
            );
        }
    }
    for haystack in &haystacks {
        for secret in SECRETS {
            assert!(
                !haystack
                    .windows(secret.len())
                    .any(|w| w == secret.as_bytes()),
                "{secret} reached {}:\n{content}",
                file.display()
            );
        }
    }
}

fn records(content: &str) -> Vec<Value> {
    content
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[tokio::test]
async fn http_and_sse_exchanges_are_recorded_without_credentials() {
    let fake = FakeUpstream::start(|mut ex| async move {
        let _ = ex.read_body().await;
        ex.conn
            .write(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nSet-Cookie: {COOKIE}\r\nTransfer-Encoding: chunked\r\n\r\n"
                )
                .as_bytes(),
            )
            .await;
        for piece in ["data: {\"delta\":\"Hola\"}\n\n", "data: {\"note\":\"tok ", JWT, "\"}\n\n", "data: [DONE]\n\n"] {
            ex.conn.write(format!("{:x}\r\n{piece}\r\n", piece.len()).as_bytes()).await;
        }
        ex.conn.write(b"0\r\n\r\n").await;
    })
    .await;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("captures");
    let proxy = Proxy::recording(fake.addr, Recorder::open(&dir).unwrap()).await;

    let body = format!(
        r#"{{"model":"gpt-x","stream":true,"api_key":"{PLAIN_FIELD}","messages":[{{"role":"user","content":"my key is {KEY}"}}]}}"#
    );
    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(
            format!(
                "POST /v1/chat/completions?key={PLAIN_FIELD} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {KEY}\r\nX-Api-Key: {KEY}\r\nChatGPT-Account-Id: {ACCOUNT}\r\nCookie: {COOKIE}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
        .await;
    let (_, received) = client.read_response().await;
    assert!(
        String::from_utf8(received).unwrap().contains(JWT),
        "the live stream is never redacted"
    );

    let files = captures(&dir, 1).await;
    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let (file, content) = &files[0];
    assert_eq!(
        std::fs::metadata(file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_no_secret(file, content);
    let records = records(content);
    assert_eq!(records[0]["k"], "exchange");
    assert_eq!(records[0]["method"], "POST");
    let response_text: String = records
        .iter()
        .filter(|r| r["k"] == "body" && r["dir"] == "response")
        .map(|r| r["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        response_text,
        "data: {\"delta\":\"Hola\"}\n\ndata: {\"note\":\"tok [tw-redacted]\"}\n\ndata: [DONE]\n\n"
    );
    assert!(
        records
            .iter()
            .any(|r| r["k"] == "body_end" && r["dir"] == "response" && r["complete"] == true)
    );
    assert_eq!(records.last().unwrap()["complete"], true);
}

#[tokio::test]
async fn websocket_frames_are_decoded_and_redacted_before_writing() {
    // CPA answers the upgrade with permessage-deflate and sends compressed messages that carry credentials.
    let fake = FakeUpstream::start(|ex| async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (mut stream, _) = ex.conn.into_parts();
        stream
            .write_all(
                b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\nSec-WebSocket-Extensions: permessage-deflate\r\n\r\n",
            )
            .await
            .unwrap();
        let mut deflater = Deflater::new(false);
        for text in [
            format!(r#"{{"type":"response.created","session_token":"{PLAIN_FIELD}"}}"#),
            format!(r#"{{"type":"response.output_text.delta","delta":"use {KEY}"}}"#),
        ] {
            let frame = encode_frame(true, true, opcode::TEXT, None, &deflater.compress(text.as_bytes()));
            stream.write_all(&frame).await.unwrap();
        }
        let mut sink = Vec::new();
        let _ = stream.read_to_end(&mut sink).await;
    })
    .await;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("captures");
    let proxy = Proxy::recording(fake.addr, Recorder::open(&dir).unwrap()).await;

    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(
            format!(
                "GET /v1/responses HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\n\
Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Extensions: permessage-deflate\r\nAuthorization: Bearer {JWT}\r\n\r\n"
            )
            .as_bytes(),
        )
        .await;
    let head = client.read_head().await;
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    // Client frames are masked and compressed: the credential is not visible in the wire bytes.
    let mut deflater = Deflater::new(false);
    let create = format!(
        r#"{{"type":"response.create","model":"claude-sonnet","api_key":"{KEY}","input":"hola"}}"#
    );
    let frame = encode_frame(
        true,
        true,
        opcode::TEXT,
        Some([9, 8, 7, 6]),
        &deflater.compress(create.as_bytes()),
    );
    assert!(!frame.windows(7).any(|w| w == b"LIVEKEY"));
    client.write(&frame).await;
    let close = encode_frame(
        true,
        false,
        opcode::CLOSE,
        Some([1, 1, 1, 1]),
        &[0x03, 0xe8],
    );
    client.write(&close).await;
    // Read the two server messages through the tunnel, then leave.
    let _ = client.read_exact(4).await;
    drop(client);

    let files = captures(&dir, 1).await;
    let (file, content) = &files[0];
    assert_no_secret(file, content);
    let records = records(content);
    let ws: Vec<(String, String)> = records
        .iter()
        .filter(|r| r["k"] == "ws" && r["opcode"] == 1)
        .map(|r| {
            (
                r["dir"].as_str().unwrap().to_owned(),
                r["text"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert!(
        records
            .iter()
            .any(|r| r["k"] == "ws_open" && r["permessage_deflate"] == true)
    );
    // c2s and s2c interleave freely; each direction keeps its order.
    for expected in [
        (
            "s2c",
            r#"{"type":"response.created","session_token":"[tw-redacted]"}"#,
        ),
        (
            "s2c",
            r#"{"type":"response.output_text.delta","delta":"use [tw-redacted]"}"#,
        ),
        (
            "c2s",
            r#"{"type":"response.create","model":"claude-sonnet","api_key":"[tw-redacted]","input":"hola"}"#,
        ),
    ] {
        assert!(
            ws.iter()
                .any(|(dir, text)| (dir.as_str(), text.as_str()) == expected),
            "missing {expected:?} in {ws:?}"
        );
    }
    assert_eq!(ws.len(), 3, "{ws:?}");
    assert!(
        records
            .iter()
            .any(|r| r["k"] == "ws" && r["dir"] == "c2s" && r["close_code"] == 1000)
    );
}

#[tokio::test]
async fn limit_responses_are_noted_in_the_capture() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("captures");
    let proxy = Proxy::recording(support::closed_port(), Recorder::open(&dir).unwrap()).await;
    let mut client = RawConn::connect(proxy.addr).await;
    client
        .write(format!("GET /v1/models HTTP/1.1\r\nHost: x\r\nX-Api-Key: {KEY}\r\n\r\n").as_bytes())
        .await;
    let (head, _) = client.read_response().await;
    assert!(head.starts_with("HTTP/1.1 503"));
    let files = captures(&dir, 1).await;
    assert_no_secret(&files[0].0, &files[0].1);
    assert!(records(&files[0].1).iter().any(|r| {
        r["k"] == "note"
            && r["text"]
                .as_str()
                .unwrap()
                .starts_with("limit response 503")
    }));
}
