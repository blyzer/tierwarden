//! Capture files (D05 §5 P11): one JSON Lines file per exchange in a local directory.
//!
//! - The directory is 0700 and every file 0600; a directory inside a git work tree is refused (captures hold
//!   prompts and PII and never go to git, D01 §A4).
//! - The live path only calls [`Tap`] methods: each is a non-blocking `try_send` of a reference-counted copy,
//!   accounted against a byte budget (8 MiB per exchange, D05 §9.5). Over budget, the capture is marked
//!   incomplete and stops; the live copy never waits.
//! - A writer task per exchange redacts ([`crate::redact`]) **before** serializing anything, decodes WebSocket
//!   bytes with the passive decoder ([`crate::ws`]) and writes one record per line.
//!
//! Bodies are recorded in segments ending at a line feed (an SSE line never straddles two segments, so a
//! credential cannot hide across a chunk boundary); a body without line feeds is one segment at its end. For
//! `Legacy` both edges carry the same bytes, so each direction is recorded once.
//!
//! Records: `exchange` (request head), `response`, `body` (`dir`, `us`, `text` or `b64`), `body_end`,
//! `ws_open`, `ws` (`dir`, `us`, `opcode`, `text`/`b64`, or `close_code`/`reason`), `ws_undecodable`,
//! `note`, `truncated`, `incomplete`, `end`. `us` is microseconds since the exchange started.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use bytes::Bytes;
use http::{HeaderMap, Method, Uri, Version};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio::sync::mpsc;
use tokio::time::Instant;
use tracing::warn;

use crate::redact;
use crate::ws::{self, Decoder, Deflate, Direction};

/// In-flight bytes one exchange may have queued for its writer (D05 §9.5: 8 MiB per socket).
pub const DEFAULT_BUDGET: usize = 8 * 1024 * 1024;
/// Bytes recorded per body direction; the rest is cut with a `truncated` record.
pub const DEFAULT_MAX_RECORDED: usize = 8 * 1024 * 1024;
/// Events queued per exchange before the tap gives up (each event is one body frame or socket read).
const QUEUE: usize = 4096;

/// Which body of an HTTP exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyDir {
    Request,
    Response,
}

impl BodyDir {
    fn as_str(self) -> &'static str {
        match self {
            BodyDir::Request => "request",
            BodyDir::Response => "response",
        }
    }
}

/// The request head as received, before redaction.
#[derive(Clone, Debug)]
pub struct RequestHead {
    pub method: String,
    pub target: String,
    pub version: String,
    pub headers: Vec<(String, Vec<u8>)>,
}

impl RequestHead {
    pub fn new(method: &Method, uri: &Uri, version: Version, headers: &HeaderMap) -> Self {
        Self {
            method: method.to_string(),
            target: uri.to_string(),
            version: format!("{version:?}"),
            headers: header_list(headers),
        }
    }
}

fn header_list(headers: &HeaderMap) -> Vec<(String, Vec<u8>)> {
    headers
        .iter()
        .map(|(name, value)| (name.as_str().to_owned(), value.as_bytes().to_vec()))
        .collect()
}

enum Event {
    Response {
        at: Duration,
        status: u16,
        headers: Vec<(String, Vec<u8>)>,
    },
    Body {
        at: Duration,
        dir: BodyDir,
        data: Bytes,
    },
    BodyEnd {
        at: Duration,
        dir: BodyDir,
        complete: bool,
    },
    WsOpen {
        at: Duration,
        deflate: Option<Deflate>,
    },
    WsData {
        at: Duration,
        dir: Direction,
        data: Bytes,
    },
    Note {
        at: Duration,
        text: String,
    },
}

/// Opens capture files for exchanges. Cheap to clone.
#[derive(Clone, Debug)]
pub struct Recorder {
    inner: Arc<RecorderInner>,
}

#[derive(Debug)]
struct RecorderInner {
    dir: PathBuf,
    seq: AtomicU64,
    budget: usize,
    max_recorded: usize,
}

/// The capture directory cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error(
        "capture directory {0} is inside a git work tree; captures hold prompts and must stay out of git"
    )]
    InsideGit(PathBuf),
    #[error("capture directory {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl Recorder {
    /// Creates (or reuses) `dir` with mode 0700 and records there. Refuses a directory inside a git work tree.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self, OpenError> {
        Self::open_with(dir, DEFAULT_BUDGET, DEFAULT_MAX_RECORDED)
    }

    /// Like [`Recorder::open`] with an explicit tap budget and recorded-bytes cap.
    pub fn open_with(
        dir: impl Into<PathBuf>,
        budget: usize,
        max_recorded: usize,
    ) -> Result<Self, OpenError> {
        let dir = dir.into();
        let io_err = |source| OpenError::Io {
            path: dir.clone(),
            source,
        };
        create_private_dir(&dir).map_err(io_err)?;
        let dir = dir.canonicalize().map_err(io_err)?;
        if dir
            .ancestors()
            .any(|ancestor| ancestor.join(".git").exists())
        {
            return Err(OpenError::InsideGit(dir));
        }
        Ok(Self {
            inner: Arc::new(RecorderInner {
                dir,
                seq: AtomicU64::new(0),
                budget,
                max_recorded,
            }),
        })
    }

    /// The capture directory (canonical).
    pub fn dir(&self) -> &Path {
        &self.inner.dir
    }

    /// Starts the capture of one exchange; must be called inside a tokio runtime.
    pub fn begin(&self, head: RequestHead) -> Tap {
        let seq = self.inner.seq.fetch_add(1, Ordering::Relaxed);
        let unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let path = self
            .inner
            .dir
            .join(format!("{unix_ms}-{}-{seq:06}.jsonl", std::process::id()));
        let (tx, rx) = mpsc::channel(QUEUE);
        let shared = Arc::new(TapShared {
            started: Instant::now(),
            inflight: AtomicUsize::new(0),
            budget: self.inner.budget,
            broken: AtomicBool::new(false),
        });
        let writer = Writer::new(path, shared.clone(), self.inner.max_recorded);
        tokio::spawn(writer.run(head, unix_ms, rx));
        Tap { shared, tx }
    }
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

struct TapShared {
    started: Instant,
    inflight: AtomicUsize,
    budget: usize,
    broken: AtomicBool,
}

/// Live-path handle of one exchange capture. Every method returns at once; none can fail the request.
#[derive(Clone)]
pub struct Tap {
    shared: Arc<TapShared>,
    tx: mpsc::Sender<Event>,
}

impl Tap {
    fn at(&self) -> Duration {
        self.shared.started.elapsed()
    }

    fn send(&self, event: Event, bytes: usize) {
        if self.shared.broken.load(Ordering::Relaxed) {
            return;
        }
        let inflight = self.shared.inflight.fetch_add(bytes, Ordering::Relaxed) + bytes;
        if inflight > self.shared.budget || self.tx.try_send(event).is_err() {
            self.shared.inflight.fetch_sub(bytes, Ordering::Relaxed);
            self.shared.broken.store(true, Ordering::Relaxed);
        }
    }

    /// The capture lost events (budget or queue exceeded); the file says so in an `incomplete` record.
    pub fn is_incomplete(&self) -> bool {
        self.shared.broken.load(Ordering::Relaxed)
    }

    pub fn response_head(&self, status: u16, headers: &HeaderMap) {
        let event = Event::Response {
            at: self.at(),
            status,
            headers: header_list(headers),
        };
        self.send(event, 0);
    }

    pub fn body(&self, dir: BodyDir, data: Bytes) {
        let len = data.len();
        self.send(
            Event::Body {
                at: self.at(),
                dir,
                data,
            },
            len,
        );
    }

    pub fn body_end(&self, dir: BodyDir, complete: bool) {
        self.send(
            Event::BodyEnd {
                at: self.at(),
                dir,
                complete,
            },
            0,
        );
    }

    /// The socket switched protocols; `deflate` as negotiated in the `101`.
    pub fn ws_open(&self, deflate: Option<Deflate>) {
        self.send(
            Event::WsOpen {
                at: self.at(),
                deflate,
            },
            0,
        );
    }

    /// Bytes read from one side of a tunneled socket, in wire order.
    pub fn ws_data(&self, dir: Direction, data: Bytes) {
        let len = data.len();
        self.send(
            Event::WsData {
                at: self.at(),
                dir,
                data,
            },
            len,
        );
    }

    /// Free text about the exchange (e.g. which limit response was generated). Redacted like the rest.
    pub fn note(&self, text: impl Into<String>) {
        self.send(
            Event::Note {
                at: self.at(),
                text: text.into(),
            },
            0,
        );
    }
}

/// Splits a body into segments ending at a line feed and caps what is recorded.
struct Segmenter {
    pending: Vec<u8>,
    recorded: usize,
    max: usize,
    truncated: bool,
}

enum Segment {
    Data(Vec<u8>),
    Truncated,
}

impl Segmenter {
    fn new(max: usize) -> Self {
        Self {
            pending: Vec::new(),
            recorded: 0,
            max,
            truncated: false,
        }
    }

    fn push(&mut self, data: &[u8], out: &mut Vec<Segment>) {
        if self.truncated {
            return;
        }
        self.pending.extend_from_slice(data);
        if let Some(last) = self.pending.iter().rposition(|byte| *byte == b'\n') {
            let segment: Vec<u8> = self.pending.drain(..=last).collect();
            self.emit(segment, out);
        }
        if !self.truncated && self.recorded + self.pending.len() > self.max {
            self.pending = Vec::new();
            self.truncated = true;
            out.push(Segment::Truncated);
        }
    }

    fn finish(&mut self, out: &mut Vec<Segment>) {
        if !self.truncated && !self.pending.is_empty() {
            let segment = std::mem::take(&mut self.pending);
            self.emit(segment, out);
        }
    }

    fn emit(&mut self, segment: Vec<u8>, out: &mut Vec<Segment>) {
        if self.recorded + segment.len() > self.max {
            self.truncated = true;
            self.pending = Vec::new();
            out.push(Segment::Truncated);
        } else {
            self.recorded += segment.len();
            out.push(Segment::Data(segment));
        }
    }
}

struct Writer {
    path: PathBuf,
    shared: Arc<TapShared>,
    request: Segmenter,
    response: Segmenter,
    ws: Option<WsState>,
    reported_incomplete: bool,
}

struct WsState {
    c2s: Option<Decoder>,
    s2c: Option<Decoder>,
}

/// Puts the (already redacted) payload under `text` when it is UTF-8, else under `b64`.
fn put_payload(record: &mut Map<String, Value>, redacted: &[u8]) {
    match std::str::from_utf8(redacted) {
        Ok(text) => record.insert("text".into(), Value::String(text.to_owned())),
        Err(_) => record.insert("b64".into(), Value::String(BASE64.encode(redacted))),
    };
}

fn redacted_headers(headers: &[(String, Vec<u8>)]) -> Value {
    Value::Array(
        headers
            .iter()
            .map(|(name, value)| {
                let value = redact::header_value(name, value);
                json!([name, String::from_utf8_lossy(&value)])
            })
            .collect(),
    )
}

fn micros(at: Duration) -> u64 {
    u64::try_from(at.as_micros()).unwrap_or(u64::MAX)
}

impl Writer {
    fn new(path: PathBuf, shared: Arc<TapShared>, max_recorded: usize) -> Self {
        Self {
            path,
            shared,
            request: Segmenter::new(max_recorded),
            response: Segmenter::new(max_recorded),
            ws: None,
            reported_incomplete: false,
        }
    }

    async fn run(mut self, head: RequestHead, unix_ms: u128, mut rx: mpsc::Receiver<Event>) {
        let file = match open_private_file(&self.path).await {
            Ok(file) => file,
            Err(error) => {
                warn!(path = %self.path.display(), %error, "cannot create capture file; exchange not recorded");
                return;
            }
        };
        let mut out = BufWriter::new(file);
        let mut lines = vec![json!({
            "k": "exchange",
            "started_unix_ms": unix_ms,
            "method": head.method,
            "target": redact::uri(&head.target),
            "version": head.version,
            "headers": redacted_headers(&head.headers),
        })];
        let mut failed = false;
        loop {
            for line in lines.drain(..) {
                if let Err(error) = write_line(&mut out, &line).await {
                    if !failed {
                        warn!(path = %self.path.display(), %error, "capture write failed; rest of the exchange not recorded");
                    }
                    failed = true;
                }
            }
            if !failed && rx.is_empty() {
                let _ = out.flush().await;
            }
            let Some(event) = rx.recv().await else { break };
            self.handle(event, &mut lines);
            while let Ok(event) = rx.try_recv() {
                self.handle(event, &mut lines);
            }
            self.check_incomplete(&mut lines);
        }
        self.check_incomplete(&mut lines);
        let incomplete = self.reported_incomplete;
        lines.push(json!({ "k": "end", "us": micros(self.shared.started.elapsed()), "complete": !incomplete }));
        for line in &lines {
            if !failed && write_line(&mut out, line).await.is_err() {
                failed = true;
            }
        }
        let _ = out.flush().await;
    }

    fn check_incomplete(&mut self, lines: &mut Vec<Value>) {
        if !self.reported_incomplete && self.shared.broken.load(Ordering::Relaxed) {
            self.reported_incomplete = true;
            lines.push(json!({ "k": "incomplete", "reason": "tap budget or queue exceeded; later events dropped" }));
        }
    }

    fn handle(&mut self, event: Event, lines: &mut Vec<Value>) {
        match event {
            Event::Response { at, status, headers } => lines.push(json!({
                "k": "response", "us": micros(at), "status": status, "headers": redacted_headers(&headers),
            })),
            Event::Body { at, dir, data } => {
                self.shared.inflight.fetch_sub(data.len(), Ordering::Relaxed);
                let mut segments = Vec::new();
                self.segmenter(dir).push(&data, &mut segments);
                push_segments(lines, at, dir, segments);
            }
            Event::BodyEnd { at, dir, complete } => {
                let mut segments = Vec::new();
                self.segmenter(dir).finish(&mut segments);
                push_segments(lines, at, dir, segments);
                lines.push(json!({ "k": "body_end", "us": micros(at), "dir": dir.as_str(), "complete": complete }));
            }
            Event::WsOpen { at, deflate } => {
                self.ws = Some(WsState {
                    c2s: Some(Decoder::new(Direction::ClientToServer, deflate)),
                    s2c: Some(Decoder::new(Direction::ServerToClient, deflate)),
                });
                lines.push(json!({
                    "k": "ws_open",
                    "us": micros(at),
                    "permessage_deflate": deflate.is_some(),
                    "client_no_context_takeover": deflate.is_some_and(|d| d.client_no_context_takeover),
                    "server_no_context_takeover": deflate.is_some_and(|d| d.server_no_context_takeover),
                }));
            }
            Event::WsData { at, dir, data } => {
                self.shared.inflight.fetch_sub(data.len(), Ordering::Relaxed);
                self.ws_data(at, dir, &data, lines);
            }
            Event::Note { at, text } => {
                let text = String::from_utf8_lossy(&redact::bytes(text.as_bytes())).into_owned();
                lines.push(json!({ "k": "note", "us": micros(at), "text": text }));
            }
        }
    }

    fn segmenter(&mut self, dir: BodyDir) -> &mut Segmenter {
        match dir {
            BodyDir::Request => &mut self.request,
            BodyDir::Response => &mut self.response,
        }
    }

    fn ws_data(&mut self, at: Duration, dir: Direction, data: &[u8], lines: &mut Vec<Value>) {
        let Some(state) = self.ws.as_mut() else {
            return;
        };
        let slot = match dir {
            Direction::ClientToServer => &mut state.c2s,
            Direction::ServerToClient => &mut state.s2c,
        };
        let Some(decoder) = slot.as_mut() else { return };
        match decoder.push(data) {
            Ok(messages) => {
                for message in messages {
                    lines.push(ws_record(at, dir, &message));
                }
            }
            Err(error) => {
                *slot = None;
                lines.push(json!({
                    "k": "ws_undecodable", "us": micros(at), "dir": dir.as_str(), "error": error.to_string(),
                }));
            }
        }
    }
}

fn push_segments(lines: &mut Vec<Value>, at: Duration, dir: BodyDir, segments: Vec<Segment>) {
    for segment in segments {
        match segment {
            Segment::Data(data) => {
                let mut record = Map::new();
                record.insert("k".into(), "body".into());
                record.insert("us".into(), micros(at).into());
                record.insert("dir".into(), dir.as_str().into());
                put_payload(&mut record, &redact::bytes(&data));
                lines.push(Value::Object(record));
            }
            Segment::Truncated => {
                lines.push(json!({ "k": "truncated", "us": micros(at), "dir": dir.as_str() }));
            }
        }
    }
}

fn ws_record(at: Duration, dir: Direction, message: &ws::Message) -> Value {
    let mut record = Map::new();
    record.insert("k".into(), "ws".into());
    record.insert("us".into(), micros(at).into());
    record.insert("dir".into(), dir.as_str().into());
    record.insert("opcode".into(), message.opcode.into());
    if message.opcode == ws::opcode::CLOSE && message.payload.len() >= 2 {
        let code = u16::from_be_bytes([message.payload[0], message.payload[1]]);
        let reason = redact::bytes(&message.payload[2..]);
        record.insert("close_code".into(), code.into());
        record.insert(
            "reason".into(),
            String::from_utf8_lossy(&reason).into_owned().into(),
        );
    } else {
        put_payload(&mut record, &redact::bytes(&message.payload));
    }
    Value::Object(record)
}

async fn open_private_file(path: &Path) -> io::Result<tokio::fs::File> {
    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    options.open(path).await
}

async fn write_line(out: &mut BufWriter<tokio::fs::File>, line: &Value) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(line).map_err(io::Error::other)?;
    bytes.push(b'\n');
    out.write_all(&bytes).await
}
