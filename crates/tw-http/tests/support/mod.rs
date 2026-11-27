//! Test harness: a scripted fake CPA speaking raw HTTP/1 bytes, a raw client, and the proxy under test.
//!
//! Raw bytes on both sides make the byte-fidelity checks exact: header case, header order and body bytes.

#![allow(dead_code)]

use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tw_http::{LegacyExecutor, LimitResponse};
use tw_upstream::{ConnectRetry, LegacyUpstream};

/// Any single read or write taking longer than this fails the test (catches buffering and hangs).
pub const IO_TIMEOUT: Duration = Duration::from_secs(5);

/// Short retry policy so refusal tests run in well under a second.
pub const FAST_RETRY: ConnectRetry = ConnectRetry {
    interval: Duration::from_millis(50),
    budget: Duration::from_millis(500),
};

/// A loopback port nobody listens on (bound, then released).
pub fn closed_port() -> SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap()
}

pub fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Value of the first header called `name` (case-insensitive) in a raw head.
pub fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.split("\r\n").skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

/// One HTTP/1 connection read and written as raw bytes, with a small decoder for chunked bodies.
pub struct RawConn {
    stream: TcpStream,
    buf: Vec<u8>,
}

impl RawConn {
    pub fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            buf: Vec::new(),
        }
    }

    pub async fn connect(addr: SocketAddr) -> Self {
        let stream = TcpStream::connect(addr).await.unwrap();
        stream.set_nodelay(true).unwrap();
        Self::new(stream)
    }

    pub async fn write(&mut self, bytes: &[u8]) {
        timeout(IO_TIMEOUT, self.stream.write_all(bytes))
            .await
            .expect("write timed out")
            .expect("write failed");
    }

    /// Reads more bytes into the buffer; `false` on EOF.
    async fn fill(&mut self) -> bool {
        let mut tmp = [0u8; 16 * 1024];
        let n = timeout(IO_TIMEOUT, self.stream.read(&mut tmp))
            .await
            .expect("read timed out")
            .expect("read failed");
        self.buf.extend_from_slice(&tmp[..n]);
        n > 0
    }

    /// The head up to and including the blank line, or `None` on EOF before it.
    pub async fn try_read_head(&mut self) -> Option<String> {
        loop {
            if let Some(end) = find(&self.buf, b"\r\n\r\n") {
                let head: Vec<u8> = self.buf.drain(..end + 4).collect();
                return Some(String::from_utf8(head).expect("non-UTF-8 head"));
            }
            if !self.fill().await {
                return None;
            }
        }
    }

    pub async fn read_head(&mut self) -> String {
        self.try_read_head()
            .await
            .expect("EOF before the end of the head")
    }

    pub async fn read_exact(&mut self, len: usize) -> Vec<u8> {
        while self.buf.len() < len {
            assert!(
                self.fill().await,
                "EOF after {} of {len} bytes",
                self.buf.len()
            );
        }
        self.buf.drain(..len).collect()
    }

    async fn read_line(&mut self) -> Vec<u8> {
        loop {
            if let Some(end) = find(&self.buf, b"\r\n") {
                let line: Vec<u8> = self.buf.drain(..end + 2).collect();
                return line[..end].to_vec();
            }
            assert!(self.fill().await, "EOF inside a chunk line");
        }
    }

    /// Next chunk of a chunked body; `None` after the last chunk and its trailers.
    pub async fn read_chunk(&mut self) -> Option<Vec<u8>> {
        let line = self.read_line().await;
        let line = std::str::from_utf8(&line).expect("chunk size line");
        let size = line.split(';').next().unwrap().trim();
        let size = usize::from_str_radix(size, 16).expect("chunk size");
        if size == 0 {
            while !self.read_line().await.is_empty() {}
            return None;
        }
        let data = self.read_exact(size).await;
        assert_eq!(
            self.read_exact(2).await,
            b"\r\n",
            "chunk not followed by CRLF"
        );
        Some(data)
    }

    /// De-chunked bytes until at least `len` bytes are in; chunk boundaries do not matter.
    pub async fn read_chunked_at_least(&mut self, len: usize) -> Vec<u8> {
        let mut out = Vec::new();
        while out.len() < len {
            out.extend(self.read_chunk().await.expect("body ended early"));
        }
        out
    }

    pub async fn read_chunked_body(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        while let Some(chunk) = self.read_chunk().await {
            out.extend(chunk);
        }
        out
    }

    /// Reads a full response: head plus a `Content-Length` or chunked body.
    pub async fn read_response(&mut self) -> (String, Vec<u8>) {
        let head = self.read_head().await;
        let body = if let Some(len) = header(&head, "content-length") {
            self.read_exact(len.parse().unwrap()).await
        } else if header(&head, "transfer-encoding")
            .is_some_and(|te| te.eq_ignore_ascii_case("chunked"))
        {
            self.read_chunked_body().await
        } else {
            self.read_to_end().await
        };
        (head, body)
    }

    pub async fn read_to_end(&mut self) -> Vec<u8> {
        while self.fill().await {}
        std::mem::take(&mut self.buf)
    }

    /// The socket and the bytes already read past what was consumed.
    pub fn into_parts(self) -> (TcpStream, Vec<u8>) {
        (self.stream, self.buf)
    }
}

/// One accepted connection whose request head has been read.
pub struct Exchange {
    pub conn: RawConn,
    pub head: String,
}

impl Exchange {
    /// The request body announced by `Content-Length` (empty without it).
    pub async fn read_body(&mut self) -> Vec<u8> {
        match header(&self.head, "content-length") {
            Some(len) => self.conn.read_exact(len.parse().unwrap()).await,
            None => Vec::new(),
        }
    }
}

/// A fake CPA: every accepted connection is counted, its request head recorded, and handed to the script.
pub struct FakeUpstream {
    pub addr: SocketAddr,
    connections: Arc<AtomicUsize>,
    heads: Arc<Mutex<Vec<String>>>,
    task: JoinHandle<()>,
}

impl FakeUpstream {
    pub async fn start<H, F>(script: H) -> Self
    where
        H: Fn(Exchange) -> F + Send + Sync + 'static,
        F: Future<Output = ()> + Send + 'static,
    {
        Self::serve(TcpListener::bind("127.0.0.1:0").await.unwrap(), script)
    }

    pub async fn start_on<H, F>(addr: SocketAddr, script: H) -> Self
    where
        H: Fn(Exchange) -> F + Send + Sync + 'static,
        F: Future<Output = ()> + Send + 'static,
    {
        Self::serve(TcpListener::bind(addr).await.unwrap(), script)
    }

    fn serve<H, F>(listener: TcpListener, script: H) -> Self
    where
        H: Fn(Exchange) -> F + Send + Sync + 'static,
        F: Future<Output = ()> + Send + 'static,
    {
        let addr = listener.local_addr().unwrap();
        let connections = Arc::new(AtomicUsize::new(0));
        let heads = Arc::new(Mutex::new(Vec::new()));
        let script = Arc::new(script);
        let (count, record) = (connections.clone(), heads.clone());
        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                count.fetch_add(1, Ordering::SeqCst);
                // Like CPA: Go sets TCP_NODELAY on every TCP connection by default.
                stream.set_nodelay(true).unwrap();
                let (script, record) = (script.clone(), record.clone());
                tokio::spawn(async move {
                    let mut conn = RawConn::new(stream);
                    let Some(head) = conn.try_read_head().await else {
                        return;
                    };
                    record.lock().unwrap().push(head.clone());
                    script(Exchange { conn, head }).await;
                });
            }
        });
        Self {
            addr,
            connections,
            heads,
            task,
        }
    }

    /// TCP connections accepted so far: one per attempt that reached the fake.
    pub fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    /// Request heads received so far, in order.
    pub fn heads(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }
}

impl Drop for FakeUpstream {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The proxy under test on a loopback port. Dropping it shuts it down.
pub struct Proxy {
    pub addr: SocketAddr,
    shutdown: Option<oneshot::Sender<()>>,
    pub task: JoinHandle<io::Result<()>>,
}

impl Proxy {
    pub async fn start(upstream: SocketAddr, retry: ConnectRetry, limit: LimitResponse) -> Self {
        let executor = LegacyExecutor::new(LegacyUpstream::new(upstream).with_retry(retry), limit);
        Self::with_executor(executor).await
    }

    /// Proxy in front of `upstream` recording into `recorder`.
    pub async fn recording(upstream: SocketAddr, recorder: tw_record::Recorder) -> Self {
        let executor = LegacyExecutor::new(
            LegacyUpstream::new(upstream).with_retry(FAST_RETRY),
            LimitResponse::default(),
        )
        .with_recorder(recorder);
        Self::with_executor(executor).await
    }

    pub async fn with_executor(executor: LegacyExecutor) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (shutdown, stop) = oneshot::channel::<()>();
        let task = tokio::spawn(tw_http::serve(
            listener,
            executor,
            async {
                let _ = stop.await;
            },
            Duration::from_secs(5),
        ));
        Self {
            addr,
            shutdown: Some(shutdown),
            task,
        }
    }

    /// Proxy in front of `upstream` with the fast retry policy and the default limit response.
    pub async fn to(upstream: SocketAddr) -> Self {
        Self::start(upstream, FAST_RETRY, LimitResponse::default()).await
    }

    pub fn shutdown(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
    }
}
