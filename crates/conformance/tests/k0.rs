//! K0 (D05 §6 P9, D01 F0): `Legacy` against the goldens.
//!
//! - HTTP/SSE: same status and head byte for byte (CPA's `Date` included), same body bytes.
//! - WebSocket (≥ 20 sessions, one cancelled, with upstream errors): the frame bytes of both directions,
//!   in order, are identical on the other side; and the capture, after the passive decoder, holds the same
//!   message sequence per direction (redacted).
//! - The fake CPA sees exactly 1 attempt per delivered session; with CPA down the client gets the limit
//!   response, and once CPA is back nothing is delivered twice.
//! - 0 planted credentials in the captures.

#[path = "../../tw-http/tests/support/mod.rs"]
mod support;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use support::{Exchange, FAST_RETRY, FakeUpstream, Proxy, RawConn, closed_port, header};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::{sleep, timeout};
use tw_conformance::{PLANTED, bytes, decode_b64, goldens};
use tw_record::{Recorder, redact};

fn goldens_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("goldens")
}

fn render(golden: &Value) -> String {
    serde_json::to_string_pretty(golden).unwrap() + "\n"
}

/// Goldens as committed on disk, by name.
fn load(kind: &str) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(goldens_dir()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let golden: Value =
                serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            if golden["kind"] == kind {
                out.insert(golden["name"].as_str().unwrap().to_owned(), golden);
            }
        }
    }
    out
}

#[test]
fn goldens_on_disk_match_the_generator() {
    let dir = goldens_dir();
    let generated = goldens();
    if std::env::var_os("TW_BLESS").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|ext| ext == "json") {
                std::fs::remove_file(path).unwrap();
            }
        }
        for golden in &generated {
            std::fs::write(
                dir.join(format!("{}.json", golden["name"].as_str().unwrap())),
                render(golden),
            )
            .unwrap();
        }
    }
    let on_disk = std::fs::read_dir(&dir)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "json")
        })
        .count();
    assert_eq!(
        on_disk,
        generated.len(),
        "stale goldens: run TW_BLESS=1 cargo test -p tw-conformance --test k0"
    );
    for golden in &generated {
        let path = dir.join(format!("{}.json", golden["name"].as_str().unwrap()));
        let disk = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            disk == render(golden),
            "{} differs from the generator: run TW_BLESS=1",
            path.display()
        );
    }
    let ws = generated.iter().filter(|g| g["kind"] == "ws").count();
    assert!(ws >= 20, "K0 needs ≥ 20 WS sessions, have {ws}");
    assert!(generated.iter().any(|g| g["end"] == "client_cancel"));
    assert!(
        generated
            .iter()
            .any(|g| g["name"].as_str().unwrap().contains("upstream_error"))
    );
}

fn golden_name(head: &str) -> String {
    let target = head.split(' ').nth(1).unwrap();
    target.split("golden=").nth(1).unwrap().to_owned()
}

/// Fake CPA that plays every golden of `goldens`, checking that it receives exactly the golden's bytes.
async fn golden_upstream(
    goldens: Arc<BTreeMap<String, Value>>,
    errors: Arc<Mutex<Vec<String>>>,
    addr: Option<std::net::SocketAddr>,
) -> FakeUpstream {
    let script = move |ex: Exchange| {
        let (goldens, errors) = (goldens.clone(), errors.clone());
        async move {
            let name = golden_name(&ex.head);
            let golden = goldens[&name].clone();
            let fail = |what: String| errors.lock().unwrap().push(format!("{name}: {what}"));
            if golden["kind"] == "http" {
                play_http(ex, &golden, fail).await;
            } else {
                play_ws(ex, &golden, fail).await;
            }
        }
    };
    match addr {
        Some(addr) => FakeUpstream::start_on(addr, script).await,
        None => FakeUpstream::start(script).await,
    }
}

async fn play_http(mut ex: Exchange, golden: &Value, fail: impl Fn(String)) {
    let mut received = ex.head.clone().into_bytes();
    received.extend(ex.read_body().await);
    if received != bytes(&golden["request"]) {
        fail(format!(
            "request differs:\n{}",
            String::from_utf8_lossy(&received)
        ));
    }
    for piece in golden["response_pieces"].as_array().unwrap() {
        ex.conn.write(&bytes(piece)).await;
        sleep(Duration::from_millis(1)).await;
    }
}

async fn play_ws(ex: Exchange, golden: &Value, fail: impl Fn(String)) {
    if ex.head.as_bytes() != bytes(&golden["request"]) {
        fail(format!("handshake differs:\n{}", ex.head));
    }
    let mut conn = ex.conn;
    let mut first = golden["switching_head"]
        .as_str()
        .unwrap()
        .as_bytes()
        .to_vec();
    first.extend(bytes(&golden["early"]));
    conn.write(&first).await;
    for (i, step) in golden["steps"].as_array().unwrap().iter().enumerate() {
        let frame = bytes(&step["frame"]);
        if step["dir"] == "s2c" {
            conn.write(&frame).await;
        } else if conn.read_exact(frame.len()).await != frame {
            fail(format!("c2s step {i} differs"));
        }
    }
    let (mut stream, leftover) = conn.into_parts();
    if !leftover.is_empty() {
        fail(format!("{} unexpected c2s bytes", leftover.len()));
    }
    if golden["end"] != "upstream_eof" {
        // Close handshake or client cancel: the tunnel must close CPA's side.
        let mut rest = Vec::new();
        match timeout(Duration::from_secs(3), stream.read_to_end(&mut rest)).await {
            Ok(_) if rest.is_empty() => {}
            Ok(_) => fail(format!("{} unexpected c2s bytes at the end", rest.len())),
            Err(_) => fail("CPA's side never closed".to_owned()),
        }
    }
}

async fn client_http(proxy: &Proxy, golden: &Value) -> Result<(), String> {
    let mut client = RawConn::connect(proxy.addr).await;
    client.write(&bytes(&golden["request"])).await;
    let head = client.read_head().await;
    if head != golden["expect_head"].as_str().unwrap() {
        return Err(format!("head differs:\n{head}"));
    }
    let body = if let Some(len) = header(&head, "content-length") {
        client.read_exact(len.parse().unwrap()).await
    } else {
        client.read_chunked_body().await
    };
    if body != bytes(&golden["expect_body"]) {
        return Err(format!(
            "body differs ({} vs {} bytes)",
            body.len(),
            bytes(&golden["expect_body"]).len()
        ));
    }
    Ok(())
}

async fn client_ws(proxy: &Proxy, golden: &Value) -> Result<(), String> {
    let mut client = RawConn::connect(proxy.addr).await;
    client.write(&bytes(&golden["request"])).await;
    let head = client.read_head().await;
    if head != golden["switching_head"].as_str().unwrap() {
        return Err(format!("101 differs:\n{head}"));
    }
    let early = bytes(&golden["early"]);
    if client.read_exact(early.len()).await != early {
        return Err("frames written with the 101 differ".to_owned());
    }
    for (i, step) in golden["steps"].as_array().unwrap().iter().enumerate() {
        let frame = bytes(&step["frame"]);
        if step["dir"] == "c2s" {
            client.write(&frame).await;
        } else if client.read_exact(frame.len()).await != frame {
            return Err(format!("s2c step {i} differs"));
        }
    }
    let (mut stream, leftover) = client.into_parts();
    if !leftover.is_empty() {
        return Err(format!("{} unexpected s2c bytes", leftover.len()));
    }
    match golden["end"].as_str().unwrap() {
        "client_cancel" => drop(stream),
        end => {
            if end == "close" {
                stream.shutdown().await.unwrap();
            }
            let mut rest = Vec::new();
            match timeout(Duration::from_secs(3), stream.read_to_end(&mut rest)).await {
                Ok(_) if rest.is_empty() => {}
                Ok(_) => return Err(format!("{} unexpected s2c bytes at the end", rest.len())),
                Err(_) => return Err("the tunnel never closed".to_owned()),
            }
        }
    }
    Ok(())
}

/// Capture files by golden name, once `expected` of them have their `end` record.
async fn captures(dir: &Path, expected: usize) -> HashMap<String, Vec<Value>> {
    for _ in 0..500 {
        let files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        let contents: Vec<String> = files
            .iter()
            .map(|f| std::fs::read_to_string(f).unwrap())
            .collect();
        if files.len() == expected && contents.iter().all(|c| c.contains("\"k\":\"end\"")) {
            for content in &contents {
                for secret in PLANTED {
                    assert!(
                        !content.contains(secret),
                        "planted credential {secret} reached a capture"
                    );
                }
            }
            return contents
                .iter()
                .map(|c| {
                    let records: Vec<Value> = c
                        .lines()
                        .map(|l| serde_json::from_str(l).unwrap())
                        .collect();
                    for record in &records {
                        if let Some(b64) = record["b64"].as_str() {
                            let decoded = decode_b64(b64);
                            for secret in PLANTED {
                                assert!(
                                    !decoded
                                        .windows(secret.len())
                                        .any(|w| w == secret.as_bytes()),
                                    "{secret} in base64 payload"
                                );
                            }
                        }
                    }
                    (
                        golden_name(&format!("X {} Y", records[0]["target"].as_str().unwrap())),
                        records,
                    )
                })
                .collect();
        }
        sleep(Duration::from_millis(10)).await;
    }
    panic!("captures never finished");
}

/// (opcode, payload) of a `ws` capture record.
fn captured_message(record: &Value) -> (u64, Vec<u8>) {
    let code = record["opcode"].as_u64().unwrap();
    let payload = if let Some(close) = record["close_code"].as_u64() {
        let mut payload = (close as u16).to_be_bytes().to_vec();
        payload.extend_from_slice(record["reason"].as_str().unwrap().as_bytes());
        payload
    } else if let Some(text) = record["text"].as_str() {
        text.as_bytes().to_vec()
    } else {
        decode_b64(record["b64"].as_str().unwrap())
    };
    (code, payload)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn k0_http_and_sse_goldens_are_byte_identical() {
    let goldens = Arc::new(load("http"));
    assert!(goldens.len() >= 10);
    let errors = Arc::new(Mutex::new(Vec::new()));
    let fake = golden_upstream(goldens.clone(), errors.clone(), None).await;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("captures");
    let proxy = Proxy::recording(fake.addr, Recorder::open(&dir).unwrap()).await;

    let mut failures = Vec::new();
    for (name, golden) in goldens.iter() {
        if let Err(error) = client_http(&proxy, golden).await {
            failures.push(format!("{name}: {error}"));
        }
    }
    failures.extend(errors.lock().unwrap().drain(..));
    assert!(
        failures.is_empty(),
        "K0 HTTP/SSE failures:\n{}",
        failures.join("\n")
    );
    assert_eq!(
        fake.connections(),
        goldens.len(),
        "exactly 1 attempt per delivered request"
    );
    let captures = captures(&dir, goldens.len()).await;
    assert!(
        captures
            .values()
            .all(|records| records.last().unwrap()["complete"] == true)
    );
    eprintln!(
        "K0 HTTP/SSE: {} goldens byte-identical, {} attempts, 0 credentials in captures",
        goldens.len(),
        fake.connections()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn k0_websocket_goldens_are_byte_identical_both_ways() {
    let goldens = Arc::new(load("ws"));
    assert!(
        goldens.len() >= 20,
        "K0 needs ≥ 20 WS sessions, have {}",
        goldens.len()
    );
    let errors = Arc::new(Mutex::new(Vec::new()));
    let fake = golden_upstream(goldens.clone(), errors.clone(), None).await;
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("captures");
    let proxy = Proxy::recording(fake.addr, Recorder::open(&dir).unwrap()).await;

    let mut failures = Vec::new();
    for (name, golden) in goldens.iter() {
        if let Err(error) = client_ws(&proxy, golden).await {
            failures.push(format!("{name}: {error}"));
        }
    }
    // The fake checks the end of each socket asynchronously.
    sleep(Duration::from_millis(300)).await;
    failures.extend(errors.lock().unwrap().drain(..));
    assert!(
        failures.is_empty(),
        "K0 WS failures:\n{}",
        failures.join("\n")
    );
    assert_eq!(
        fake.connections(),
        goldens.len(),
        "exactly 1 attempt per socket"
    );

    // After the passive decoder, the capture holds the golden's messages per direction (redacted).
    let captures = captures(&dir, goldens.len()).await;
    let mut messages = 0;
    for (name, golden) in goldens.iter() {
        let records = &captures[name];
        assert!(
            records.iter().all(|r| r["k"] != "ws_undecodable"),
            "{name}: decoder failed"
        );
        for dir in ["c2s", "s2c"] {
            let expected: Vec<(u64, Vec<u8>)> = golden["messages"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|m| m["dir"] == dir)
                .map(|m| {
                    (
                        m["opcode"].as_u64().unwrap(),
                        redact::bytes(&bytes(&m["payload"])).into_owned(),
                    )
                })
                .collect();
            let got: Vec<(u64, Vec<u8>)> = records
                .iter()
                .filter(|r| r["k"] == "ws" && r["dir"] == dir)
                .map(captured_message)
                .collect();
            assert_eq!(got, expected, "{name} {dir}: captured messages differ");
            messages += got.len();
        }
    }
    eprintln!(
        "K0 WS: {} sessions byte-identical both ways, {} attempts, {messages} messages matched after the passive decoder, 0 credentials in captures",
        goldens.len(),
        fake.connections()
    );
}

#[tokio::test]
async fn k0_cpa_down_gets_the_limit_response_and_nothing_is_delivered_twice() {
    let goldens = Arc::new(load("http"));
    let addr = closed_port();
    let proxy = Proxy::to(addr).await;
    let golden = &goldens["chat_stream"];

    let mut client = RawConn::connect(proxy.addr).await;
    client.write(&bytes(&golden["request"])).await;
    let (head, _) = client.read_response().await;
    assert!(head.starts_with("HTTP/1.1 503 "), "{head}");
    assert_eq!(header(&head, "retry-after"), Some("5"));

    let errors = Arc::new(Mutex::new(Vec::new()));
    let fake = golden_upstream(goldens.clone(), errors.clone(), Some(addr)).await;
    client_http(&proxy, golden).await.unwrap();
    assert!(
        errors.lock().unwrap().is_empty(),
        "{:?}",
        errors.lock().unwrap()
    );
    assert_eq!(
        fake.connections(),
        1,
        "the refused request must not be replayed once CPA is back"
    );
    let _ = FAST_RETRY;
}
