//! Capture files: permissions, refusal inside git, redaction before writing, budget overflow.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Method, Uri, Version};
use serde_json::Value;
use tw_record::capture::{OpenError, Recorder};
use tw_record::ws::{Deflate, Deflater, Direction, encode_frame, opcode};
use tw_record::{BodyDir, RequestHead};

fn head(headers: &[(&'static str, &str)]) -> RequestHead {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        map.append(*name, HeaderValue::from_str(value).unwrap());
    }
    RequestHead::new(
        &Method::POST,
        &Uri::from_static("/v1/responses?key=plainkey123"),
        Version::HTTP_11,
        &map,
    )
}

/// Waits until the single capture file in `dir` has its `end` record, and returns its records.
async fn records(dir: &Path) -> Vec<Value> {
    for _ in 0..200 {
        let files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        if let [file] = files.as_slice() {
            let text = std::fs::read_to_string(file).unwrap();
            if text.contains("\"k\":\"end\"") {
                return text
                    .lines()
                    .map(|line| serde_json::from_str(line).unwrap())
                    .collect();
            }
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("capture never finished");
}

#[test]
fn directory_inside_a_git_work_tree_is_refused() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join(".git")).unwrap();
    let error = Recorder::open(root.path().join("captures")).unwrap_err();
    assert!(matches!(error, OpenError::InsideGit(_)), "{error}");
}

#[tokio::test]
async fn files_are_private_and_secrets_never_reach_them() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("captures");
    let recorder = Recorder::open(&dir).unwrap();
    assert_eq!(
        std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );

    let key = concat!("sk-", "ant-api03-SECRETSECRETSECRET");
    let jwt = concat!("eyJ", "hbGciOiJSUzI1NiJ9.eyJzdWIiOiJ1c2VyIn0.U0lHTkFUVVJF");
    let tap = recorder.begin(head(&[
        ("authorization", &format!("Bearer {key}")),
        ("x-api-key", key),
        ("content-type", "application/json"),
    ]));
    // A credential split across two body frames still ends in one segment.
    let body = format!("{{\"model\":\"m\",\"api_key\":\"{key}\"}}\n");
    let (a, b) = body.as_bytes().split_at(25);
    tap.body(BodyDir::Request, Bytes::copy_from_slice(a));
    tap.body(BodyDir::Request, Bytes::copy_from_slice(b));
    tap.body_end(BodyDir::Request, true);
    let mut response_headers = HeaderMap::new();
    response_headers.insert(
        "set-cookie",
        HeaderValue::from_str(&format!("session={jwt}")).unwrap(),
    );
    tap.response_head(101, &response_headers);
    tap.ws_open(Some(Deflate::default()));
    let mut deflater = Deflater::new(false);
    let message =
        format!("{{\"type\":\"response.create\",\"token\":\"{jwt}\",\"input\":\"hola\"}}");
    let frame = encode_frame(
        true,
        true,
        opcode::TEXT,
        Some([1, 2, 3, 4]),
        &deflater.compress(message.as_bytes()),
    );
    for piece in frame.chunks(7) {
        tap.ws_data(Direction::ClientToServer, Bytes::copy_from_slice(piece));
    }
    tap.ws_data(
        Direction::ServerToClient,
        Bytes::from(encode_frame(
            true,
            false,
            opcode::TEXT,
            None,
            format!("auth {key}").as_bytes(),
        )),
    );
    tap.note(format!("upstream said Bearer {key}"));
    drop(tap);

    let records = records(&dir).await;
    let file = std::fs::read_dir(&dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(
        std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let raw = std::fs::read_to_string(&file).unwrap();
    for secret in [key, jwt, "plainkey123", "SECRETSECRET"] {
        assert!(
            !raw.contains(secret),
            "secret {secret} reached the capture:\n{raw}"
        );
    }
    let ws: Vec<&Value> = records.iter().filter(|r| r["k"] == "ws").collect();
    assert_eq!(ws.len(), 2);
    assert_eq!(
        ws[0]["text"],
        r#"{"type":"response.create","token":"[tw-redacted]","input":"hola"}"#
    );
    assert_eq!(ws[1]["text"], "auth [tw-redacted]");
    assert_eq!(records[0]["target"], "/v1/responses?key=[tw-redacted]");
    assert_eq!(records.last().unwrap()["complete"], true);
}

#[tokio::test]
async fn over_budget_marks_the_capture_incomplete_without_blocking() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("captures");
    let recorder = Recorder::open_with(&dir, 1024, 1 << 20).unwrap();
    let tap = recorder.begin(head(&[]));
    let started = std::time::Instant::now();
    for _ in 0..100 {
        tap.body(BodyDir::Response, Bytes::from(vec![b'x'; 512]));
    }
    assert!(
        started.elapsed() < Duration::from_millis(50),
        "the tap must never wait"
    );
    assert!(tap.is_incomplete());
    drop(tap);
    let records = records(&dir).await;
    assert!(records.iter().any(|r| r["k"] == "incomplete"));
    assert_eq!(records.last().unwrap()["complete"], false);
}
