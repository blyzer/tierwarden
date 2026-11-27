//! K2 (D05 §6 P9, D01 F0): TTFT overhead of `Legacy` ≤ 5 ms p95, upstream fake with a 50 ms tick.
//!
//! TTFT = from writing the request on an open keep-alive connection to receiving the first SSE event. Real
//! clients keep connections open: on the live system (lsof on :8317, 3 samples) omp held 1 persistent
//! connection to CPA and the GUI 2. Each worker opens its two connections (to the fake and to the proxy)
//! once, during the warm-up, and the proxy reuses its own to the fake. The overhead comes from paired samples: one request straight to the fake and one through
//! the proxy, started together as two tasks, with the one spawned first alternating from pair to pair. Both
//! halves run under the same load at the same instant, so a stall of the host hits both; pairs taken back to
//! back share only slow drift, and on a loaded host their direct-vs-direct spread alone exceeded the gate.
//! `PAIRS_IN_FLIGHT` pairs run at a time, staggered by a fraction of the tick so their connects do not come
//! in bursts: 8 requests in flight (peak of 7-8 in the live window, D05 blanco), half of them direct, sampled
//! every millisecond into the report. The gate is the p95 of the per-pair differences (proxy − direct) over
//! `PAIRS` pairs, not the difference of two separately measured p95s. Warm-up pairs before and cool-down
//! pairs after are run and discarded: no measured pair sees lazy initialisation, the ramp-up or the drain.
//! `Legacy` and `Legacy` with G12 recording get one paired run each, and a direct-vs-direct run reports the
//! noise floor of the host (not gated). Numbers go to stderr and to `$CARGO_TARGET_TMPDIR/k2.json`.
//! Run in the dev profile, they are an upper bound.

#[path = "../../tw-http/tests/support/mod.rs"]
mod support;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use support::{FakeUpstream, Proxy, RawConn};
use tokio::time::{Instant, sleep};
use tw_record::Recorder;

const TICK: Duration = Duration::from_millis(50);
const IN_FLIGHT: usize = 8;
const PAIRS_IN_FLIGHT: usize = IN_FLIGHT / 2;
/// Run and discarded before measuring: first connections pay for lazy initialisation, the load ramps up.
const WARMUP_PAIRS: usize = 64;
/// Measured pairs per proxy variant.
const PAIRS: usize = 1000;
/// Run and discarded after measuring, so `IN_FLIGHT` requests stay in flight until the last measured pair ends.
const COOLDOWN_PAIRS: usize = PAIRS_IN_FLIGHT;
const REQUEST: &[u8] = b"POST /v1/chat/completions HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"stream\":true}";
const BODY: &[u8] = b"{\"stream\":true}";
const FIRST: &[u8] = b"data: {\"choices\":[{\"delta\":{\"content\":\"Hola\"}}]}\n\n";
const GATE: Duration = Duration::from_millis(5);

const _: () = assert!(PAIRS >= 1000, "K2 rests on at least 1000 pairs");

/// Requests in flight right now, across all workers.
static LOAD: AtomicUsize = AtomicUsize::new(0);

/// One request on `conn`, kept open for the next; returns the TTFT and the connection.
async fn ttft(mut conn: RawConn) -> (Duration, RawConn) {
    LOAD.fetch_add(1, Ordering::SeqCst);
    let started = Instant::now();
    conn.write(REQUEST).await;
    let head = conn.read_head().await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(conn.read_chunked_at_least(FIRST.len()).await, FIRST);
    let ttft = started.elapsed();
    let _ = conn.read_chunked_body().await;
    LOAD.fetch_sub(1, Ordering::SeqCst);
    (ttft, conn)
}

#[derive(Clone, Copy)]
struct Pair {
    direct: Duration,
    proxied: Duration,
}

/// The measured pairs of one paired run, and the requests in flight sampled every millisecond meanwhile.
struct Run {
    pairs: Vec<Pair>,
    load: Vec<usize>,
    /// CPU time of the whole process (clients, fake and proxy) over the run, warm-up and cool-down included.
    cpu: Duration,
}

/// Runs warm-up, measured and cool-down pairs (`fake` against `proxy`), `PAIRS_IN_FLIGHT` at a time, and
/// returns the measured ones. Pair numbers come from one shared counter, so the phases follow each other
/// without the load draining in between.
async fn paired(fake: SocketAddr, proxy: SocketAddr) -> Run {
    let cpu_before = cpu();
    let next = Arc::new(AtomicUsize::new(0));
    let measured = WARMUP_PAIRS..WARMUP_PAIRS + PAIRS;
    let total = measured.end + COOLDOWN_PAIRS;
    // Off the runtime, so sampling does not compete with the requests for its workers.
    let sampler = {
        let (next, measured) = (next.clone(), measured.clone());
        tokio::task::spawn_blocking(move || {
            let mut load = Vec::new();
            loop {
                let n = next.load(Ordering::SeqCst);
                if n >= measured.end {
                    return load;
                }
                if n > measured.start {
                    load.push(LOAD.load(Ordering::SeqCst));
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        })
    };
    let workers: Vec<_> = (0..PAIRS_IN_FLIGHT)
        .map(|w| {
            let (next, measured) = (next.clone(), measured.clone());
            tokio::spawn(async move {
                sleep(TICK * w as u32 / PAIRS_IN_FLIGHT as u32).await;
                let (mut to_fake, mut to_proxy) =
                    (RawConn::connect(fake).await, RawConn::connect(proxy).await);
                let mut pairs = Vec::new();
                loop {
                    let n = next.fetch_add(1, Ordering::SeqCst);
                    if n >= total {
                        return pairs;
                    }
                    let (direct, proxied) = if n % 2 == 0 {
                        let direct = tokio::spawn(ttft(to_fake));
                        (direct, tokio::spawn(ttft(to_proxy)))
                    } else {
                        let proxied = tokio::spawn(ttft(to_proxy));
                        (tokio::spawn(ttft(to_fake)), proxied)
                    };
                    let (direct, conn) = direct.await.unwrap();
                    to_fake = conn;
                    let (proxied, conn) = proxied.await.unwrap();
                    to_proxy = conn;
                    let pair = Pair { direct, proxied };
                    if measured.contains(&n) {
                        pairs.push(pair);
                    }
                }
            })
        })
        .collect();
    let mut pairs = Vec::with_capacity(PAIRS);
    for worker in workers {
        pairs.extend(worker.await.unwrap());
    }
    assert_eq!(pairs.len(), PAIRS);
    Run {
        pairs,
        load: sampler.await.unwrap(),
        cpu: cpu().saturating_sub(cpu_before),
    }
}

fn nanos(d: Duration) -> i64 {
    i64::try_from(d.as_nanos()).unwrap()
}

fn sorted(values: impl Iterator<Item = i64>) -> Vec<i64> {
    let mut values: Vec<i64> = values.collect();
    values.sort_unstable();
    values
}

/// Nearest-rank percentile of an ascending slice.
fn percentile(sorted: &[i64], p: f64) -> i64 {
    let rank = ((p / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

fn ms(ns: i64) -> f64 {
    (ns as f64 / 1e3).round() / 1e3
}

/// CPU time (user + system) of this whole process so far, from `ps`: `getrusage` needs unsafe, forbidden here.
fn cpu() -> Duration {
    let out = std::process::Command::new("ps")
        .args(["-o", "time=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let secs = text
        .trim()
        .split(':')
        .fold(0.0, |acc, part| acc * 60.0 + part.parse::<f64>().unwrap());
    Duration::from_secs_f64(secs)
}

/// One streamed answer of the fake CPA: head, a tick, the first event, `[DONE]`.
async fn respond(conn: &mut RawConn) {
    conn.write(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n",
    )
    .await;
    sleep(TICK).await;
    conn.write(format!("{:x}\r\n", FIRST.len()).as_bytes())
        .await;
    conn.write(FIRST).await;
    conn.write(b"\r\ne\r\ndata: [DONE]\n\n\r\n0\r\n\r\n").await;
}

fn summary(sorted: &[i64]) -> Value {
    json!({
        "n": sorted.len(),
        "min_ms": ms(sorted[0]),
        "p50_ms": ms(percentile(sorted, 50.0)),
        "p95_ms": ms(percentile(sorted, 95.0)),
        "p99_ms": ms(percentile(sorted, 99.0)),
        "max_ms": ms(sorted[sorted.len() - 1]),
    })
}

/// Per-pair overhead (proxy − direct, signed) of one paired run.
struct Overhead {
    p50: i64,
    p95: i64,
    report: Value,
}

impl Overhead {
    fn of(run: &Run) -> Self {
        let pairs = &run.pairs;
        let direct = sorted(pairs.iter().map(|p| nanos(p.direct)));
        let proxied = sorted(pairs.iter().map(|p| nanos(p.proxied)));
        let overhead = sorted(pairs.iter().map(|p| nanos(p.proxied) - nanos(p.direct)));
        let load = &run.load;
        let mean_load = load.iter().sum::<usize>() as f64 / load.len() as f64;
        let full = load.iter().filter(|&&n| n == IN_FLIGHT).count() as f64 / load.len() as f64;
        Self {
            p50: percentile(&overhead, 50.0),
            p95: percentile(&overhead, 95.0),
            report: json!({
                "direct": summary(&direct),
                "proxied": summary(&proxied),
                "overhead": summary(&overhead),
                "in_flight": {
                    "samples": load.len(),
                    "mean": (mean_load * 100.0).round() / 100.0,
                    "min": load.iter().min(),
                    "full_pct": (full * 1000.0).round() / 10.0,
                },
            }),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn k2_ttft_overhead_p95_is_within_5_ms() {
    // Keeps the connection open for the next request, like CPA (Go's server keeps HTTP/1.1 alive).
    let fake = FakeUpstream::start(|mut ex| async move {
        let _ = ex.read_body().await;
        loop {
            respond(&mut ex.conn).await;
            if ex.conn.try_read_head().await.is_none() {
                return;
            }
            let _ = ex.conn.read_exact(BODY.len()).await;
        }
    })
    .await;
    let proxy = Proxy::to(fake.addr).await;
    let root = tempfile::tempdir().unwrap();
    let recording = Proxy::recording(
        fake.addr,
        Recorder::open(root.path().join("captures")).unwrap(),
    )
    .await;

    // Each proxy is dropped after its run, so no idle upstream connection outlives it.
    let legacy_run = paired(fake.addr, proxy.addr).await;
    drop(proxy);
    let recorded_run = paired(fake.addr, recording.addr).await;
    drop(recording);
    let floor_run = paired(fake.addr, fake.addr).await;
    let total = (WARMUP_PAIRS + PAIRS + COOLDOWN_PAIRS) as f64;
    // Every pair costs one direct request; the floor's second request is direct too, the others proxied.
    let proxy_cpu_us = |run: &Run| {
        ((run.cpu.as_secs_f64() - floor_run.cpu.as_secs_f64()) / total * 1e7).round() / 10.0
    };
    let (legacy_cpu, recorded_cpu) = (proxy_cpu_us(&legacy_run), proxy_cpu_us(&recorded_run));
    let legacy = Overhead::of(&legacy_run);
    let recorded = Overhead::of(&recorded_run);
    let floor = Overhead::of(&floor_run);
    let gate = nanos(GATE);
    let report = json!({
        "gate": "K2", "method": "paired", "tick_ms": TICK.as_millis() as u64, "in_flight": IN_FLIGHT,
        "pairs_in_flight": PAIRS_IN_FLIGHT, "warmup_pairs": WARMUP_PAIRS, "pairs": PAIRS,
        "cooldown_pairs": COOLDOWN_PAIRS,
        "profile": if cfg!(debug_assertions) { "dev" } else { "release" },
        "legacy": legacy.report, "legacy_recording": recorded.report,
        "direct_vs_direct": { "difference": floor.report["overhead"], "in_flight": floor.report["in_flight"] },
        "overhead_p95_ms": ms(legacy.p95), "overhead_p50_ms": ms(legacy.p50),
        "overhead_recording_p95_ms": ms(recorded.p95), "overhead_recording_p50_ms": ms(recorded.p50),
        "noise_floor_p95_ms": ms(floor.p95), "threshold_ms": ms(gate),
        "proxy_cpu_us_per_request": legacy_cpu, "proxy_recording_cpu_us_per_request": recorded_cpu,
        "process_cpu_s": { "legacy": legacy_run.cpu.as_secs_f64(), "legacy_recording": recorded_run.cpu.as_secs_f64(),
            "direct_vs_direct": floor_run.cpu.as_secs_f64() },
    });
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("k2.json");
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    eprintln!("K2 {}", serde_json::to_string(&report).unwrap());
    assert!(
        legacy.p95 <= gate,
        "K2 failed: p95 of per-pair TTFT overhead {} ms > {} ms",
        ms(legacy.p95),
        ms(gate)
    );
    assert!(
        recorded.p95 <= gate,
        "K2 failed with recording: p95 of per-pair TTFT overhead {} ms > {} ms",
        ms(recorded.p95),
        ms(gate)
    );
}
