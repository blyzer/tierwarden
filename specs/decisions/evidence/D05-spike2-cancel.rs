// D05 evidence. Cargo deps: tokio{full}, axum 0.8, reqwest 0.13{default-features=false, stream, rustls}, futures 0.3, bytes 1; edition 2024
use axum::{Router, body::Body, routing::get};
use futures::StreamExt;
use std::sync::{Arc, atomic::{AtomicU64, Ordering}};
use std::time::{Duration, Instant};

struct Guard(Arc<AtomicU64>, Instant);
impl Drop for Guard { fn drop(&mut self) { self.0.store(self.1.elapsed().as_millis() as u64 + 1, Ordering::SeqCst); } }

#[tokio::main]
async fn main() {
    let t0 = Instant::now();
    let dropped = Arc::new(AtomicU64::new(0));
    // fake upstream: endless SSE, one chunk / 50 ms, drop guard tells us when the stream is cancelled
    let d2 = dropped.clone();
    let upstream = Router::new().route("/sse", get(move || {
        let g = Guard(d2.clone(), t0);
        async move {
            let s = futures::stream::unfold((0u32, g), |(i, g)| async move {
                tokio::time::sleep(Duration::from_millis(50)).await;
                Some((Ok::<_, std::io::Error>(bytes::Bytes::from(format!("data: {i}\n\n"))), (i + 1, g)))
            });
            axum::response::Response::builder().header("content-type", "text/event-stream").body(Body::from_stream(s)).unwrap()
        }
    }));
    let ul = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let uport = ul.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(ul, upstream).await.unwrap() });

    // gateway: proxies the upstream stream chunk by chunk (no buffering)
    let client = reqwest::Client::new();
    let gw = Router::new().route("/v1/stream", get(move || {
        let c = client.clone();
        async move {
            let r = c.get(format!("http://127.0.0.1:{uport}/sse")).send().await.unwrap();
            axum::response::Response::builder().header("content-type", "text/event-stream").body(Body::from_stream(r.bytes_stream())).unwrap()
        }
    }));
    let gl = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let gport = gl.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(gl, gw).await.unwrap() });

    // client: read first chunk then disconnect
    let c = reqwest::Client::new();
    let start = Instant::now();
    let resp = c.get(format!("http://127.0.0.1:{gport}/v1/stream")).send().await.unwrap();
    let mut st = resp.bytes_stream();
    let first = st.next().await.unwrap().unwrap();
    let ttfb = start.elapsed();
    println!("first chunk {:?} after {:?}", String::from_utf8_lossy(&first).trim(), ttfb);
    let cancel_at = Instant::now();
    drop(st);
    for _ in 0..200 {
        if dropped.load(Ordering::SeqCst) != 0 { break; }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    println!("upstream stream dropped {} ms after client disconnect (0 = never within 1 s)", if dropped.load(Ordering::SeqCst) == 0 { 0 } else { cancel_at.elapsed().as_millis() });
}
