// D05 evidence. No deps (std only); run as a bin in the same crate: cargo run --release --bin uds
// Lower bound of a per-chunk hop to an extension process: Unix-socket ping-pong of a length-prefixed frame.
use std::io::{Read, Write};
use std::os::unix::net::UnixListener;
use std::time::Instant;
fn main() {
    let p = format!("/tmp/d05-uds-{}.sock", std::process::id());
    let _ = std::fs::remove_file(&p);
    let l = UnixListener::bind(&p).unwrap();
    let srv = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut hdr = [0u8; 4];
        loop {
            if s.read_exact(&mut hdr).is_err() { break; }
            let n = u32::from_be_bytes(hdr) as usize;
            let mut buf = vec![0u8; n];
            s.read_exact(&mut buf).unwrap();
            s.write_all(&hdr).unwrap(); s.write_all(&buf).unwrap();
        }
    });
    let mut c = std::os::unix::net::UnixStream::connect(&p).unwrap();
    for size in [64usize, 512, 4096] {
        let payload = vec![7u8; size];
        let n = 100_000;
        let mut lat = Vec::with_capacity(n);
        let mut hdr = [0u8; 4];
        let mut buf = vec![0u8; size];
        for _ in 0..n {
            let t = Instant::now();
            c.write_all(&(size as u32).to_be_bytes()).unwrap(); c.write_all(&payload).unwrap();
            c.read_exact(&mut hdr).unwrap(); c.read_exact(&mut buf).unwrap();
            lat.push(t.elapsed().as_nanos() as u64);
        }
        lat.sort();
        println!("UDS round trip {size:>4} B: p50={} us  p99={} us  max={} us", lat[n/2]/1000, lat[n*99/100]/1000, lat[n-1]/1000);
    }
    drop(c); let _ = srv.join(); let _ = std::fs::remove_file(&p);
}
