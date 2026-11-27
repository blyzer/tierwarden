//! Passive WebSocket decoder (D05 §9.5): turns a copy of the bytes of one direction of a tunneled socket into
//! messages (opcode + payload, inflated), without ever writing to the socket.
//!
//! Covers the 4-byte client mask (RFC 6455 §5.3), extended lengths, fragmentation with control frames
//! interleaved, and `permessage-deflate` (RFC 7692) negotiated in the `101`: compressed messages carry RSV1 on
//! their first frame, get `00 00 ff ff` appended and are inflated with **one inflate state per direction**
//! kept from the start of the socket unless that direction has `*_no_context_takeover`.
//!
//! On any protocol error the decoder fails and stays failed: `permessage-deflate` cannot be resumed mid-stream,
//! so the capture of that direction is marked incomplete. The live copy is not affected.

use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};

/// Opcodes (RFC 6455 §5.2).
pub mod opcode {
    pub const CONTINUATION: u8 = 0x0;
    pub const TEXT: u8 = 0x1;
    pub const BINARY: u8 = 0x2;
    pub const CLOSE: u8 = 0x8;
    pub const PING: u8 = 0x9;
    pub const PONG: u8 = 0xA;
}

/// Which side wrote the bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Client to server: frames are masked.
    ClientToServer,
    /// Server to client: frames are not masked.
    ServerToClient,
}

impl Direction {
    /// `"c2s"` / `"s2c"`.
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::ClientToServer => "c2s",
            Direction::ServerToClient => "s2c",
        }
    }
}

/// `permessage-deflate` parameters negotiated in the `101` (RFC 7692 §7.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deflate {
    pub client_no_context_takeover: bool,
    pub server_no_context_takeover: bool,
}

impl Deflate {
    /// Parses the `Sec-WebSocket-Extensions` value of a `101`; `None` when `permessage-deflate` is not on.
    pub fn negotiated(extensions: &str) -> Option<Self> {
        extensions.split(',').find_map(|extension| {
            let mut params = extension.split(';').map(str::trim);
            if !params.next()?.eq_ignore_ascii_case("permessage-deflate") {
                return None;
            }
            let mut deflate = Deflate::default();
            for param in params {
                let name = param.split('=').next().unwrap_or("").trim();
                if name.eq_ignore_ascii_case("client_no_context_takeover") {
                    deflate.client_no_context_takeover = true;
                } else if name.eq_ignore_ascii_case("server_no_context_takeover") {
                    deflate.server_no_context_takeover = true;
                }
            }
            Some(deflate)
        })
    }

    fn no_context_takeover(&self, direction: Direction) -> bool {
        match direction {
            Direction::ClientToServer => self.client_no_context_takeover,
            Direction::ServerToClient => self.server_no_context_takeover,
        }
    }
}

/// One complete message (data messages reassembled and inflated; control frames as they are).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub opcode: u8,
    pub payload: Vec<u8>,
}

/// Why decoding stopped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeError {
    #[error("reserved bits set without a negotiated extension")]
    ReservedBits,
    #[error("frame masking does not match the direction")]
    Masking,
    #[error("invalid control frame")]
    ControlFrame,
    #[error("continuation frame without a message in progress")]
    UnexpectedContinuation,
    #[error("new data frame while a fragmented message is in progress")]
    UnfinishedMessage,
    #[error("reserved opcode {0:#x}")]
    ReservedOpcode(u8),
    #[error("message larger than {0} bytes")]
    TooLarge(usize),
    #[error("inflate failed: {0}")]
    Inflate(String),
    #[error("decoder already failed")]
    Failed,
}

/// Default cap of one reassembled (and inflated) message.
pub const DEFAULT_MAX_MESSAGE: usize = 16 * 1024 * 1024;

/// `(header length, payload length, mask)` of a frame whose header is complete.
type FrameHeader = (usize, usize, Option<[u8; 4]>);

struct Partial {
    opcode: u8,
    compressed: bool,
    data: Vec<u8>,
}

/// Decoder of one direction of one socket.
pub struct Decoder {
    direction: Direction,
    buf: Vec<u8>,
    inflate: Option<(Decompress, bool)>,
    partial: Option<Partial>,
    max_message: usize,
    failed: bool,
}

impl Decoder {
    /// Decoder for `direction`, with `deflate` as negotiated in the `101` (`None`: no compression).
    pub fn new(direction: Direction, deflate: Option<Deflate>) -> Self {
        Self {
            direction,
            buf: Vec::new(),
            inflate: deflate.map(|d| (Decompress::new(false), d.no_context_takeover(direction))),
            partial: None,
            max_message: DEFAULT_MAX_MESSAGE,
            failed: false,
        }
    }

    /// Replaces the cap of one message.
    #[must_use]
    pub fn with_max_message(mut self, max_message: usize) -> Self {
        self.max_message = max_message;
        self
    }

    /// Feeds bytes in wire order; returns the messages they complete.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Message>, DecodeError> {
        if self.failed {
            return Err(DecodeError::Failed);
        }
        self.buf.extend_from_slice(bytes);
        let mut messages = Vec::new();
        match self.drain(&mut messages) {
            Ok(()) => Ok(messages),
            Err(error) => {
                self.failed = true;
                self.buf = Vec::new();
                Err(error)
            }
        }
    }

    /// `true` when no partial frame or message is pending (the direction ended on a message boundary).
    pub fn is_idle(&self) -> bool {
        self.buf.is_empty() && self.partial.is_none()
    }

    fn drain(&mut self, messages: &mut Vec<Message>) -> Result<(), DecodeError> {
        while let Some((header_len, payload_len, mask)) = self.frame_header()? {
            let total = header_len + payload_len;
            if self.buf.len() < total {
                return Ok(());
            }
            let b0 = self.buf[0];
            let mut payload = self.buf[header_len..total].to_vec();
            self.buf.drain(..total);
            if let Some(key) = mask {
                for (i, byte) in payload.iter_mut().enumerate() {
                    *byte ^= key[i % 4];
                }
            }
            self.frame(b0, payload, messages)?;
        }
        Ok(())
    }

    /// `(header length, payload length, mask)` of the frame at the front, once its header is complete.
    fn frame_header(&self) -> Result<Option<FrameHeader>, DecodeError> {
        let buf = &self.buf;
        if buf.len() < 2 {
            return Ok(None);
        }
        let masked = buf[1] & 0x80 != 0;
        if masked != (self.direction == Direction::ClientToServer) {
            return Err(DecodeError::Masking);
        }
        let (mut header_len, payload_len) = match buf[1] & 0x7f {
            126 => {
                if buf.len() < 4 {
                    return Ok(None);
                }
                (4, u16::from_be_bytes([buf[2], buf[3]]) as u64)
            }
            127 => {
                if buf.len() < 10 {
                    return Ok(None);
                }
                (
                    10,
                    u64::from_be_bytes(buf[2..10].try_into().unwrap_or_default()),
                )
            }
            len => (2, u64::from(len)),
        };
        let payload_len = usize::try_from(payload_len)
            .ok()
            .filter(|len| *len <= self.max_message)
            .ok_or(DecodeError::TooLarge(self.max_message))?;
        let mask = if masked {
            if buf.len() < header_len + 4 {
                return Ok(None);
            }
            let key = [
                buf[header_len],
                buf[header_len + 1],
                buf[header_len + 2],
                buf[header_len + 3],
            ];
            header_len += 4;
            Some(key)
        } else {
            None
        };
        Ok(Some((header_len, payload_len, mask)))
    }

    fn frame(
        &mut self,
        b0: u8,
        payload: Vec<u8>,
        messages: &mut Vec<Message>,
    ) -> Result<(), DecodeError> {
        let fin = b0 & 0x80 != 0;
        let rsv1 = b0 & 0x40 != 0;
        let code = b0 & 0x0f;
        if b0 & 0x30 != 0 || (rsv1 && self.inflate.is_none()) {
            return Err(DecodeError::ReservedBits);
        }
        match code {
            opcode::CLOSE | opcode::PING | opcode::PONG => {
                if !fin || rsv1 || payload.len() > 125 {
                    return Err(DecodeError::ControlFrame);
                }
                messages.push(Message {
                    opcode: code,
                    payload,
                });
            }
            opcode::TEXT | opcode::BINARY => {
                if self.partial.is_some() {
                    return Err(DecodeError::UnfinishedMessage);
                }
                let partial = Partial {
                    opcode: code,
                    compressed: rsv1,
                    data: payload,
                };
                if fin {
                    messages.push(self.finish(partial)?);
                } else {
                    self.partial = Some(partial);
                }
            }
            opcode::CONTINUATION => {
                if rsv1 {
                    return Err(DecodeError::ReservedBits);
                }
                let mut partial = self
                    .partial
                    .take()
                    .ok_or(DecodeError::UnexpectedContinuation)?;
                if partial.data.len() + payload.len() > self.max_message {
                    return Err(DecodeError::TooLarge(self.max_message));
                }
                partial.data.extend_from_slice(&payload);
                if fin {
                    messages.push(self.finish(partial)?);
                } else {
                    self.partial = Some(partial);
                }
            }
            other => return Err(DecodeError::ReservedOpcode(other)),
        }
        Ok(())
    }

    fn finish(&mut self, partial: Partial) -> Result<Message, DecodeError> {
        let payload = if partial.compressed {
            let (decompress, no_context_takeover) =
                self.inflate.as_mut().ok_or(DecodeError::ReservedBits)?;
            let mut data = partial.data;
            data.extend_from_slice(&[0x00, 0x00, 0xff, 0xff]);
            let inflated = inflate(decompress, &data, self.max_message)?;
            if *no_context_takeover {
                decompress.reset(false);
            }
            inflated
        } else {
            partial.data
        };
        Ok(Message {
            opcode: partial.opcode,
            payload,
        })
    }
}

fn inflate(decompress: &mut Decompress, input: &[u8], max: usize) -> Result<Vec<u8>, DecodeError> {
    let mut out = Vec::with_capacity(input.len().saturating_mul(4).clamp(256, max.max(256)));
    let mut pos = 0;
    loop {
        if out.len() == out.capacity() {
            out.reserve(out.capacity().max(1024));
        }
        let (in_before, out_before) = (decompress.total_in(), out.len());
        let status = decompress
            .decompress_vec(&input[pos..], &mut out, FlushDecompress::Sync)
            .map_err(|error| DecodeError::Inflate(error.to_string()))?;
        pos += (decompress.total_in() - in_before) as usize;
        if out.len() > max {
            return Err(DecodeError::TooLarge(max));
        }
        if status == Status::StreamEnd {
            // A sender may close the deflate stream (BFINAL); the next message starts a new one.
            decompress.reset(false);
            return Ok(out);
        }
        let progressed = pos > 0 && decompress.total_in() != in_before || out.len() != out_before;
        if pos >= input.len() && out.len() < out.capacity() {
            return Ok(out);
        }
        if !progressed {
            return Err(DecodeError::Inflate("no progress".to_owned()));
        }
    }
}

/// Encodes one frame. For tests and goldens; the proxy never writes WebSocket frames itself.
pub fn encode_frame(
    fin: bool,
    rsv1: bool,
    code: u8,
    mask: Option<[u8; 4]>,
    payload: &[u8],
) -> Vec<u8> {
    let mut out = vec![(u8::from(fin) << 7) | (u8::from(rsv1) << 6) | (code & 0x0f)];
    let mask_bit = if mask.is_some() { 0x80 } else { 0 };
    match payload.len() {
        len @ 0..=125 => out.push(mask_bit | len as u8),
        len @ 126..=0xffff => {
            out.push(mask_bit | 126);
            out.extend_from_slice(&(len as u16).to_be_bytes());
        }
        len => {
            out.push(mask_bit | 127);
            out.extend_from_slice(&(len as u64).to_be_bytes());
        }
    }
    match mask {
        Some(key) => {
            out.extend_from_slice(&key);
            out.extend(
                payload
                    .iter()
                    .enumerate()
                    .map(|(i, byte)| byte ^ key[i % 4]),
            );
        }
        None => out.extend_from_slice(payload),
    }
    out
}

/// `permessage-deflate` sender side of one direction. For tests and goldens.
pub struct Deflater {
    compress: Compress,
    no_context_takeover: bool,
}

impl Deflater {
    pub fn new(no_context_takeover: bool) -> Self {
        Self {
            compress: Compress::new(Compression::default(), false),
            no_context_takeover,
        }
    }

    /// Compressed payload of one message (sync flush, trailing `00 00 ff ff` removed, RFC 7692 §7.2.1).
    pub fn compress(&mut self, message: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(message.len() + 64);
        let mut pos = 0;
        loop {
            if out.len() == out.capacity() {
                out.reserve(out.capacity().max(256));
            }
            let before = self.compress.total_in();
            self.compress
                .compress_vec(&message[pos..], &mut out, FlushCompress::Sync)
                .expect("deflate never fails on valid input");
            pos += (self.compress.total_in() - before) as usize;
            if pos >= message.len() && out.len() < out.capacity() {
                break;
            }
        }
        if out.ends_with(&[0x00, 0x00, 0xff, 0xff]) {
            out.truncate(out.len() - 4);
        }
        if self.no_context_takeover {
            self.compress.reset();
        }
        out
    }
}
