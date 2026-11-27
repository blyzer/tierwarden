//! K2 (D05 §6 P9, D01 F0): TTFT overhead of `Legacy` ≤ 5 ms p95, upstream fake with a 50 ms tick.
//!
//! TTFT = from opening the client connection to receiving the first SSE event, so the proxy's extra connect
//! to CPA counts. Each round runs 8 requests in flight (peak of 7-8 in the live window, D05 blanco) for each
//! mode, interleaved: direct to the fake, through the proxy, through the proxy with G12 recording. Numbers
//! go to stderr and to `$CARGO_TARGET_TMPDIR/k2.json`. Run in the dev profile, they are an upper bound.

#[path = "../../tw-http/tests/support/mod.rs"]
mod support;

use std::net::SocketAddr;
use std::time::Duration;

use serde_json::json;
use support::{FAST_RETRY, FakeUpstream, Proxy, RawConn};
use tokio::time::{Instant, sleep};
use tw_http::{LegacyExecutor, LimitResponse};
use tw_record::Recorder;
use tw_upstream::LegacyUpstream;

const TICK: Duration = Duration::from_millis(50);
const IN_FLIGHT: usize = 8;
const ROUNDS: usize = 25;
const FIRST: &[u8] = b"data: {\"choices\":[{\"delta\":{\"content\":\"Hola\"}}]}\n\n";
const GATE: Duration = Duration::from_millis(5);

async fn ttft(addr: SocketAddr) -> Duration {
    let started = Instant::now();
    let mut client = RawConn::connect(addr).await;
    client
        .write(b"POST /v1/chat/completions HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"stream\":true}")
        .await;
    let head = client.read_head().await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(client.read_chunked_at_least(FIRST.len()).await, FIRST);
    let elapsed = started.elapsed();
    let _ = client.read_chunked_body().await;
    elapsed
}

async fn round(addr: SocketAddr, samples: &mut Vec<Duration>) {
    let tasks: Vec<_> = (0..IN_FLIGHT).map(|_| tokio::spawn(ttft(addr))).collect();
    for task in tasks {
        samples.push(task.await.unwrap());
    }
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    let rank = ((p / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e6).round() / 1e3
}

fn summary(samples: &mut [Duration]) -> serde_json::Value {
    samples.sort();
    json!({
        "n": samples.len(),
        "p50_ms": ms(percentile(samples, 50.0)),
        "p95_ms": ms(percentile(samples, 95.0)),
        "p99_ms": ms(percentile(samples, 99.0)),
        "max_ms": ms(*samples.last().unwrap()),
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn k2_ttft_overhead_p95_is_within_5_ms() {
    let fake = FakeUpstream::start(|mut ex| async move {
        let _ = ex.read_body().await;
        ex.conn
            .write(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n")
            .await;
        sleep(TICK).await;
        ex.conn.write(format!("{:x}\r\n", FIRST.len()).as_bytes()).await;
        ex.conn.write(FIRST).await;
        ex.conn.write(b"\r\ne\r\ndata: [DONE]\n\n\r\n0\r\n\r\n").await;
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;
    let root = tempfile::tempdir().unwrap();
    let recording = Proxy::with_executor(
        LegacyExecutor::new(
            LegacyUpstream::new(fake.addr).with_retry(FAST_RETRY),
            LimitResponse::default(),
        )
        .with_recorder(Recorder::open(root.path().join("captures")).unwrap()),
    )
    .await;

    // Warm-up: first connections pay for lazy initialisation on both paths.
    for addr in [fake.addr, proxy.addr, recording.addr] {
        round(addr, &mut Vec::new()).await;
    }
    let (mut direct, mut proxied, mut recorded) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..ROUNDS {
        round(fake.addr, &mut direct).await;
        round(proxy.addr, &mut proxied).await;
        round(recording.addr, &mut recorded).await;
    }

    let direct_s = summary(&mut direct);
    let proxy_s = summary(&mut proxied);
    let record_s = summary(&mut recorded);
    let overhead = percentile(&proxied, 95.0).saturating_sub(percentile(&direct, 95.0));
    let overhead_rec = percentile(&recorded, 95.0).saturating_sub(percentile(&direct, 95.0));
    let overhead_p50 = percentile(&proxied, 50.0).saturating_sub(percentile(&direct, 50.0));
    let report = json!({
        "gate": "K2", "tick_ms": TICK.as_millis() as u64, "in_flight": IN_FLIGHT,
        "profile": if cfg!(debug_assertions) { "dev" } else { "release" },
        "direct": direct_s, "legacy": proxy_s, "legacy_recording": record_s,
        "overhead_p95_ms": ms(overhead), "overhead_p50_ms": ms(overhead_p50),
        "overhead_recording_p95_ms": ms(overhead_rec), "threshold_ms": ms(GATE),
    });
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("k2.json");
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    eprintln!("K2 {}", serde_json::to_string(&report).unwrap());
    assert!(
        overhead <= GATE,
        "K2 failed: TTFT overhead p95 {overhead:?} > {GATE:?}"
    );
    assert!(
        overhead_rec <= GATE,
        "K2 failed with recording: TTFT overhead p95 {overhead_rec:?} > {GATE:?}"
    );
}
