// D05 evidence M5 (rev 1). Medidas: M5. Build: cargo build --release (deps: tokio{full}, serde{derive}, postcard{use-std}; edition 2024).
// Uso: `d05-spike3` ejecuta setup secuencial, 8 flujos y 200 flujos; `d05-spike3 ext <sock>` es el proceso extensión.
// Deps: tokio{full}, serde{derive}, postcard{use-std}; edition 2024.
// Host <-> extension PROCESS over Unix sockets, ONE CONNECTION PER FLOW (kernel flow control, cancel = close).
// Measures: connection setup, per-chunk latency (273 B, 50/s per stream) at 8 and 200 streams, a stalled consumer,
// cancel propagation across the process boundary, and extension RSS.
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

#[derive(Serialize, Deserialize)]
enum Req { Open { stream: u32, chunk_bytes: u32, period_ms: u32 } }
#[derive(Serialize, Deserialize)]
enum Resp { Ready, Chunk { seq: u32, sent_us: u64, payload: Vec<u8> } }

fn now_us() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros() as u64 }

async fn write_frame<T: Serialize, W: AsyncWriteExt + Unpin>(w: &mut W, v: &T) -> std::io::Result<()> {
    let b = postcard::to_stdvec(v).unwrap();
    let mut buf = Vec::with_capacity(4 + b.len());
    buf.extend_from_slice(&(b.len() as u32).to_le_bytes());
    buf.extend_from_slice(&b);
    w.write_all(&buf).await
}
async fn read_frame<T: for<'a> Deserialize<'a>, R: AsyncReadExt + Unpin>(r: &mut R) -> std::io::Result<T> {
    let mut l = [0u8; 4];
    r.read_exact(&mut l).await?;
    let mut b = vec![0u8; u32::from_le_bytes(l) as usize];
    r.read_exact(&mut b).await?;
    Ok(postcard::from_bytes(&b).unwrap())
}

async fn ext_main(sock: String) {
    let _ = std::fs::remove_file(&sock);
    let l = UnixListener::bind(&sock).unwrap();
    loop {
        let (s, _) = l.accept().await.unwrap();
        tokio::spawn(async move {
            let (mut rd, mut wr) = s.into_split();
            let Ok(Req::Open { stream, chunk_bytes, period_ms }) = read_frame(&mut rd).await else { return };
            if write_frame(&mut wr, &Resp::Ready).await.is_err() { return; }
            let mut tick = tokio::time::interval(Duration::from_millis(period_ms as u64));
            let mut seq = 0u32;
            let mut one = [0u8; 1];
            loop {
                tokio::select! {
                    r = rd.read(&mut one) => { let _ = r; println!("CANCEL {stream} {} eof", now_us()); return; }
                    _ = tick.tick() => {
                        let c = Resp::Chunk { seq, sent_us: now_us(), payload: vec![b'x'; chunk_bytes as usize] };
                        seq += 1;
                        match tokio::time::timeout(Duration::from_secs(10), write_frame(&mut wr, &c)).await {
                            Ok(Ok(())) => {}
                            _ => { println!("CANCEL {stream} {} write", now_us()); return; }
                        }
                    }
                }
            }
        });
    }
}

fn pct(v: &mut Vec<u64>, p: f64) -> u64 { v.sort_unstable(); v[((v.len() - 1) as f64 * p) as usize] }

fn rss_kb(pid: u32) -> u64 {
    let o = std::process::Command::new("ps").args(["-o", "rss=", "-p", &pid.to_string()]).output().unwrap();
    String::from_utf8_lossy(&o.stdout).trim().parse().unwrap_or(0)
}

async fn run_case(n: u32, secs: u64) {
    let sock = format!("/tmp/d05-spike3-{n}.sock");
    let mut child = tokio::process::Command::new(std::env::current_exe().unwrap())
        .args(["ext", &sock]).stdout(std::process::Stdio::piped()).kill_on_drop(true).spawn().unwrap();
    let pid = child.id().unwrap();
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let l2 = lines.clone();
    let out = child.stdout.take().unwrap();
    tokio::spawn(async move { let mut r = BufReader::new(out).lines(); while let Ok(Some(x)) = r.next_line().await { l2.lock().unwrap().push(x); } });
    while !std::path::Path::new(&sock).exists() { tokio::time::sleep(Duration::from_millis(10)).await; }
    let rss0 = rss_kb(pid);
    let lat: Arc<Mutex<Vec<u64>>> = Arc::default();
    let setup: Arc<Mutex<Vec<u64>>> = Arc::default();
    let closed_us: Arc<Mutex<Option<u64>>> = Arc::default();
    let mut hs = vec![];
    for i in 0..n {
        let (sock, lat, setup, closed_us) = (sock.clone(), lat.clone(), setup.clone(), closed_us.clone());
        hs.push(tokio::spawn(async move {
            let t = Instant::now();
            let mut s = UnixStream::connect(&sock).await.unwrap();
            write_frame(&mut s, &Req::Open { stream: i, chunk_bytes: 273, period_ms: 20 }).await.unwrap();
            let _: Resp = read_frame(&mut s).await.unwrap();
            setup.lock().unwrap().push(t.elapsed().as_micros() as u64);
            let end = Instant::now() + Duration::from_secs(secs);
            if i == 0 { tokio::time::sleep(Duration::from_secs(secs)).await; return; } // stalled consumer: never reads
            let mut mine = vec![];
            while Instant::now() < end {
                if i == 1 && t.elapsed() > Duration::from_secs(2) {
                    *closed_us.lock().unwrap() = Some(now_us());
                    break; // drop(s) = cancel
                }
                match tokio::time::timeout(Duration::from_millis(500), read_frame::<Resp, _>(&mut s)).await {
                    Ok(Ok(Resp::Chunk { sent_us, .. })) => mine.push(now_us().saturating_sub(sent_us)),
                    Ok(Ok(_)) => {}
                    _ => {}
                }
            }
            lat.lock().unwrap().extend(mine);
        }));
    }
    tokio::time::sleep(Duration::from_secs(secs.saturating_sub(1))).await;
    let rss_mid = rss_kb(pid);
    for h in hs { let _ = h.await; }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut l = lat.lock().unwrap().clone();
    let mut su = setup.lock().unwrap().clone();
    println!("--- n={n} streams (1 stalled consumer, 1 cancelled at 2 s), {secs} s, 273 B chunk every 20 ms per stream");
    println!("chunks recibidos {}; latencia emisor->receptor (us) p50 {} p99 {} max {}", l.len(), pct(&mut l, 0.5), pct(&mut l, 0.99), pct(&mut l, 1.0));
    println!("setup conexion+Open+Ready (us) p50 {} p99 {}", pct(&mut su, 0.5), pct(&mut su, 0.99));
    println!("RSS extension: inicio {} KiB, con carga {} KiB", rss0, rss_mid);
    let c = closed_us.lock().unwrap().unwrap();
    for x in lines.lock().unwrap().iter() {
        let p: Vec<&str> = x.split(' ').collect();
        if p.len() >= 3 && p[1] == "1" { println!("cancel cruzando proceso: cliente cerro -> extension lo vio en {} us ({})", p[2].parse::<u64>().unwrap().saturating_sub(c), p[3]); }
    }
    let ncancel = lines.lock().unwrap().iter().filter(|x| x.starts_with("CANCEL")).count();
    println!("flujos cancelados vistos por la extension al terminar: {ncancel}");
    let _ = child.kill().await;
}

async fn seq_setup() {
    let sock = "/tmp/d05-spike3-seq.sock".to_string();
    let mut child = tokio::process::Command::new(std::env::current_exe().unwrap())
        .args(["ext", &sock]).stdout(std::process::Stdio::null()).kill_on_drop(true).spawn().unwrap();
    while !std::path::Path::new(&sock).exists() { tokio::time::sleep(Duration::from_millis(10)).await; }
    let mut v = vec![];
    for i in 0..200u32 {
        let t = Instant::now();
        let mut s = UnixStream::connect(&sock).await.unwrap();
        write_frame(&mut s, &Req::Open { stream: i, chunk_bytes: 273, period_ms: 20 }).await.unwrap();
        let _: Resp = read_frame(&mut s).await.unwrap();
        v.push(t.elapsed().as_micros() as u64);
    }
    println!("--- setup secuencial en reposo (200 flujos, uno tras otro): conexion+Open+Ready (us) p50 {} p99 {}", pct(&mut v, 0.5), pct(&mut v, 0.99));
    let _ = child.kill().await;
}

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(String::as_str) == Some("ext") { ext_main(a[2].clone()).await; return; }
    seq_setup().await;
    run_case(8, 5).await;
    run_case(200, 5).await;
}
