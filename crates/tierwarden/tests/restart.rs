//! Process lifecycle of the real `tierwarden` binary (D01 F0: «reinicio automático probado»; D05 §5 P6/P10).
//!
//! launchd's `KeepAlive` is the supervisor; what the binary must guarantee, and what is tested here:
//! - SIGTERM / SIGINT: stop accepting, drain the stream in flight, exit 0.
//! - After a crash (SIGKILL), a new process binds the same port at once and serves (in-flight streams of the
//!   dead process are lost: the residual risk of D05 P10). Recovery time is measured.
//! - Startup failure (port busy) exits non-zero quickly, so the supervisor's throttle retries.

#[path = "../../tw-http/tests/support/mod.rs"]
mod support;

use std::net::SocketAddr;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::time::Duration;

use support::{FakeUpstream, RawConn, closed_port};
use tokio::sync::{Mutex, oneshot};
use tokio::time::{Instant, sleep};

const BIN: &str = env!("CARGO_BIN_EXE_tierwarden");
const SSE_HEAD: &str =
    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";

fn spawn(listen: SocketAddr, upstream: SocketAddr) -> Child {
    Command::new(BIN)
        .args([
            "--listen",
            &listen.to_string(),
            "--upstream",
            &upstream.to_string(),
            "--drain-secs",
            "10",
        ])
        .env("RUST_LOG", "warn")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn tierwarden")
}

fn signal(child: &Child, name: &str) {
    let status = Command::new("kill")
        .args([&format!("-{name}"), &child.id().to_string()])
        .status()
        .unwrap();
    assert!(status.success());
}

/// Time until the proxy answers `GET /v1/models` with 200 (fails after 10 s).
async fn wait_serving(addr: SocketAddr) -> Duration {
    let started = Instant::now();
    loop {
        if let Ok(stream) = tokio::net::TcpStream::connect(addr).await {
            let mut conn = RawConn::new(stream);
            conn.write(b"GET /v1/models HTTP/1.1\r\nHost: x\r\n\r\n")
                .await;
            if let Some(head) = conn.try_read_head().await
                && head.starts_with("HTTP/1.1 200")
            {
                return started.elapsed();
            }
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "proxy never served on {addr}"
        );
        sleep(Duration::from_millis(10)).await;
    }
}

async fn wait_exit(child: &mut Child, within: Duration) -> ExitStatus {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        assert!(
            started.elapsed() < within,
            "process did not exit within {within:?}"
        );
        sleep(Duration::from_millis(10)).await;
    }
}

fn models_upstream()
-> impl Fn(support::Exchange) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
    |mut ex| {
        Box::pin(async move {
            ex.conn
                .write(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
                .await
        })
    }
}

#[tokio::test]
async fn sigterm_and_sigint_drain_the_stream_in_flight_and_exit_zero() {
    for sig in ["TERM", "INT"] {
        let (go_tx, go_rx) = oneshot::channel::<()>();
        let go_rx = Arc::new(Mutex::new(Some(go_rx)));
        let fake = FakeUpstream::start(move |mut ex| {
            let go_rx = go_rx.clone();
            async move {
                if ex.head.starts_with("GET /v1/models") {
                    ex.conn
                        .write(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}")
                        .await;
                    return;
                }
                ex.conn.write(SSE_HEAD.as_bytes()).await;
                ex.conn.write(b"e\r\ndata: before\n\n\r\n").await;
                let go = go_rx.lock().await.take().unwrap();
                let _ = go.await;
                ex.conn.write(b"d\r\ndata: after\n\n\r\n0\r\n\r\n").await;
            }
        })
        .await;
        let listen = closed_port();
        let mut child = spawn(listen, fake.addr);
        wait_serving(listen).await;

        let mut client = RawConn::connect(listen).await;
        client
            .write(b"GET /v1/stream HTTP/1.1\r\nHost: x\r\n\r\n")
            .await;
        assert_eq!(client.read_head().await, SSE_HEAD);
        assert_eq!(client.read_chunked_at_least(14).await, b"data: before\n\n");

        signal(&child, sig);
        let deadline = Instant::now() + Duration::from_secs(3);
        while tokio::net::TcpStream::connect(listen).await.is_ok() {
            assert!(Instant::now() < deadline, "SIG{sig}: still accepting");
            sleep(Duration::from_millis(10)).await;
        }
        assert!(
            child.try_wait().unwrap().is_none(),
            "SIG{sig}: exited before draining"
        );

        go_tx.send(()).unwrap();
        assert_eq!(
            client.read_chunked_body().await,
            b"data: after\n\n",
            "SIG{sig}: stream cut"
        );
        let status = wait_exit(&mut child, Duration::from_secs(5)).await;
        assert!(status.success(), "SIG{sig}: exit {status:?}");
    }
}

#[tokio::test]
async fn after_a_crash_a_new_process_serves_on_the_same_port_at_once() {
    let fake = FakeUpstream::start(models_upstream()).await;
    let listen = closed_port();
    let mut child = spawn(listen, fake.addr);
    wait_serving(listen).await;

    // An open client connection while the process dies: it is lost (D05 P10 residual risk), nothing else.
    let held = RawConn::connect(listen).await;
    child.kill().unwrap();
    let crashed_at = Instant::now();
    let status = wait_exit(&mut child, Duration::from_secs(5)).await;
    assert!(!status.success());

    // What launchd KeepAlive does: start it again right away.
    let mut respawned = spawn(listen, fake.addr);
    let serving = wait_serving(listen).await;
    let recovery = crashed_at.elapsed();
    eprintln!("restart: new process serving {serving:?} after spawn, {recovery:?} after the crash");
    assert!(
        recovery < Duration::from_secs(5),
        "recovery took {recovery:?}"
    );
    // The dead process's connection ends: EOF or reset, never data.
    let (mut held, _) = held.into_parts();
    let mut scratch = [0u8; 16];
    let read = tokio::time::timeout(
        Duration::from_secs(2),
        tokio::io::AsyncReadExt::read(&mut held, &mut scratch),
    )
    .await;
    assert!(matches!(read, Ok(Ok(0)) | Ok(Err(_))), "{read:?}");

    signal(&respawned, "TERM");
    assert!(
        wait_exit(&mut respawned, Duration::from_secs(5))
            .await
            .success()
    );
}

#[tokio::test]
async fn busy_port_fails_fast_with_a_non_zero_exit() {
    let busy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let listen = busy.local_addr().unwrap();
    let started = Instant::now();
    let mut child = spawn(listen, closed_port());
    let status = wait_exit(&mut child, Duration::from_secs(3)).await;
    assert_eq!(status.code(), Some(1));
    assert!(started.elapsed() < Duration::from_secs(3));
    drop(busy);
}

#[test]
fn listen_equal_to_upstream_and_bad_limit_status_are_refused() {
    let addr = closed_port().to_string();
    let same = Command::new(BIN)
        .args(["--listen", &addr, "--upstream", &addr])
        .output()
        .unwrap();
    assert_eq!(same.status.code(), Some(1));
    let other = closed_port().to_string();
    let bad = Command::new(BIN)
        .args([
            "--listen",
            &addr,
            "--upstream",
            &other,
            "--limit-status",
            "500",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
}
