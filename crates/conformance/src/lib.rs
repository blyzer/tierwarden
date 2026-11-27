//! F0 gate suite (D05 §6 P9). This library generates the K0 goldens deterministically; the gates are the
//! tests in `tests/` and the goldens live in `goldens/` (synthetic, D01 §A4: «al repo solo goldens
//! sintéticos»).
//!
//! A golden is one session as CPA would play it:
//! - `http`: the client request (raw bytes), CPA's response as the pieces CPA writes, and what the client
//!   must receive: the same head byte for byte and the same body bytes (chunk boundaries are hyper's).
//! - `ws`: the handshake, CPA's `101` (plus frames written in the same segment), then the frames in order in
//!   both directions (raw bytes: masked, fragmented, `permessage-deflate`) and how the socket ends: close
//!   handshake, client cancel or upstream EOF. `messages` lists the decoded messages per direction, which
//!   the capture (G12) must reproduce after the passive decoder and redaction.
//!
//! Regenerate with `TW_BLESS=1 cargo test -p tw-conformance --test k0 goldens_on_disk`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde_json::{Value, json};
use tw_record::ws::{Deflate, Deflater, encode_frame, opcode};

/// Synthetic credentials planted in some goldens: none may reach a capture file.
pub const PLANTED: &[&str] = &[
    "tw-golden-planted-token-0001",
    "tw-golden-planted-secret-0002",
    "tw-golden-planted-secret-0003",
];
/// `Host` the goldens are written for (Legacy forwards it untouched).
pub const HOST: &str = "127.0.0.1:8318";
const DATE: &str = "Fri, 27 Nov 2026 12:00:00 GMT";
const WS_KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";
const WS_ACCEPT: &str = "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=";

/// All goldens, HTTP first.
pub fn goldens() -> Vec<Value> {
    let mut all = http_goldens();
    all.extend(ws_goldens());
    all
}

/// Bytes as stored in a golden: `{"text": …}` when UTF-8 (reviewable, and base64 of JSON would look like a
/// JWT to secret scanners), `{"b64": …}` otherwise.
fn b64(bytes: &[u8]) -> Value {
    match std::str::from_utf8(bytes) {
        Ok(text) => json!({ "text": text }),
        Err(_) => json!({ "b64": B64.encode(bytes) }),
    }
}

/// Bytes of a golden field written by the generator (`text` or `b64`).
pub fn bytes(value: &Value) -> Vec<u8> {
    if let Some(text) = value["text"].as_str() {
        return text.as_bytes().to_vec();
    }
    decode_b64(value["b64"].as_str().expect("text or b64 field"))
}

/// Standard base64 (capture records use it for non-UTF-8 payloads).
pub fn decode_b64(text: &str) -> Vec<u8> {
    B64.decode(text).expect("valid base64")
}

/// Deterministic generator (PCG-style LCG), so goldens are reproducible.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32
    }

    fn mask(&mut self) -> [u8; 4] {
        self.next().to_be_bytes()
    }
}

enum Framing {
    Chunked,
    Length,
}

#[allow(clippy::too_many_arguments)]
fn http(
    name: &str,
    method: &str,
    path: &str,
    request_headers: &[(&str, &str)],
    request_body: &str,
    status: &str,
    response_headers: &[(&str, &str)],
    framing: Framing,
    pieces: &[Vec<u8>],
) -> Value {
    let mut request = format!(
        "{method} {path}?golden={name} HTTP/1.1\r\nHost: {HOST}\r\nUser-Agent: omp-golden/1\r\n"
    );
    for (key, value) in request_headers {
        request.push_str(&format!("{key}: {value}\r\n"));
    }
    if !request_body.is_empty() {
        request.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            request_body.len()
        ));
    }
    request.push_str("\r\n");
    request.push_str(request_body);

    let body: Vec<u8> = pieces.concat();
    let mut head = format!("HTTP/1.1 {status}\r\n");
    // The golden upstream closes after each response; Go's net/http then replaces `Connection` with `close`.
    for (key, value) in response_headers {
        if !key.eq_ignore_ascii_case("connection") {
            head.push_str(&format!("{key}: {value}\r\n"));
        }
    }
    head.push_str(&format!("Date: {DATE}\r\n"));
    head.push_str("Connection: close\r\n");
    let mut wire = Vec::new();
    match framing {
        Framing::Chunked => {
            head.push_str("Transfer-Encoding: chunked\r\n\r\n");
            for piece in pieces {
                let mut chunk = format!("{:x}\r\n", piece.len()).into_bytes();
                chunk.extend_from_slice(piece);
                chunk.extend_from_slice(b"\r\n");
                wire.push(b64(&chunk));
            }
            wire.push(b64(b"0\r\n\r\n"));
        }
        Framing::Length => {
            head.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
            wire.extend(pieces.iter().map(|piece| b64(piece)));
        }
    }
    wire.insert(0, b64(head.as_bytes()));
    json!({
        "name": name,
        "kind": "http",
        "request": b64(request.as_bytes()),
        "response_pieces": wire,
        "expect_head": head,
        "expect_body": b64(&body),
    })
}

fn sse(events: &[&str]) -> Vec<Vec<u8>> {
    events
        .iter()
        .map(|event| event.as_bytes().to_vec())
        .collect()
}

const SSE_HEADERS: &[(&str, &str)] = &[
    ("Cache-Control", "no-cache"),
    ("Connection", "keep-alive"),
    ("Content-Type", "text/event-stream"),
];
const JSON_HEADERS: &[(&str, &str)] = &[("Content-Type", "application/json; charset=utf-8")];
const CHAT_STREAM: &str =
    r#"{"model":"gpt-6.1-sol","stream":true,"messages":[{"role":"user","content":"hola"}]}"#;

fn http_goldens() -> Vec<Value> {
    let delta = |text: &str| {
        format!(
            "data: {{\"id\":\"chatcmpl-g\",\"object\":\"chat.completion.chunk\",\"choices\":[{{\"index\":0,\"delta\":{{\"content\":\"{text}\"}}}}]}}\n\n"
        )
    };
    let chat_events: Vec<String> = ["Hola", ", ", "¿qué", " tal?"]
        .iter()
        .map(|t| delta(t))
        .collect();
    let mut chat: Vec<&str> = chat_events.iter().map(String::as_str).collect();
    chat.push("data: {\"choices\":[],\"usage\":{\"prompt_tokens\":9,\"completion_tokens\":4}}\n\n");
    chat.push("data: [DONE]\n\n");
    let mut with_keepalive = chat.clone();
    with_keepalive.insert(2, ": keep-alive\n\n");

    let responses = [
        "event: response.created\ndata: {\"type\":\"response.created\",\"response\":{\"id\":\"resp_g1\",\"status\":\"in_progress\"}}\n\n",
        "event: response.reasoning_summary_text.delta\ndata: {\"type\":\"response.reasoning_summary_text.delta\",\"delta\":\"Pensando\"}\n\n",
        "event: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"Listo\"}\n\n",
        "event: response.completed\ndata: {\"type\":\"response.completed\",\"response\":{\"id\":\"resp_g1\",\"status\":\"completed\",\"usage\":{\"input_tokens\":12,\"output_tokens\":3}}}\n\n",
    ];
    let big: String = "x".repeat(100 * 1024);
    let big_event = format!("data: {{\"delta\":\"{big}\"}}\n\n").into_bytes();
    let big_pieces: Vec<Vec<u8>> = big_event
        .chunks(big_event.len() / 5 + 1)
        .map(<[u8]>::to_vec)
        .collect();
    let models: String = (0..150)
        .map(|i| format!("{{\"id\":\"model-{i:03}\",\"object\":\"model\",\"owned_by\":\"cpa\"}}"))
        .collect::<Vec<_>>()
        .join(",");
    let models = format!("{{\"object\":\"list\",\"data\":[{models}]}}");
    let planted_body = format!(
        r#"{{"model":"gpt-x","stream":true,"api_key":"{}","messages":[]}}"#,
        PLANTED[1]
    );
    let planted_auth = format!("Bearer {}", PLANTED[0]);

    vec![
        http("chat_stream", "POST", "/v1/chat/completions", &[], CHAT_STREAM, "200 OK", SSE_HEADERS, Framing::Chunked, &sse(&chat)),
        http("chat_stream_keepalive", "POST", "/v1/chat/completions", &[("Accept", "text/event-stream")], CHAT_STREAM, "200 OK", SSE_HEADERS, Framing::Chunked, &sse(&with_keepalive)),
        http(
            "chat_stream_split_crlf_utf8",
            "POST",
            "/v1/chat/completions",
            &[],
            CHAT_STREAM,
            "200 OK",
            SSE_HEADERS,
            Framing::Chunked,
            &sse(&["event: message\r\ndata: {\"delta\":\"a", "ño ✓ \\u00e9\"}\r\n\r\n", "data: [DONE]\r\n\r\n"]),
        ),
        http("responses_stream", "POST", "/v1/responses", &[("OpenAI-Beta", "responses=v1")], r#"{"model":"claude-sonnet-5-5","stream":true,"input":"hola"}"#, "200 OK", SSE_HEADERS, Framing::Chunked, &sse(&responses)),
        http(
            "error_as_first_event",
            "POST",
            "/v1/chat/completions",
            &[],
            CHAT_STREAM,
            "200 OK",
            SSE_HEADERS,
            Framing::Chunked,
            &sse(&["data: {\"error\":{\"message\":\"upstream overloaded\",\"type\":\"server_error\"}}\n\n", "data: [DONE]\n\n"]),
        ),
        http("empty_stream", "POST", "/v1/chat/completions", &[], CHAT_STREAM, "200 OK", SSE_HEADERS, Framing::Chunked, &[]),
        http("large_event", "POST", "/v1/chat/completions", &[], CHAT_STREAM, "200 OK", SSE_HEADERS, Framing::Chunked, &big_pieces),
        http(
            "chat_json",
            "POST",
            "/v1/chat/completions",
            &[("X-Stainless-Lang", "js")],
            r#"{"model":"gpt-x","stream":false}"#,
            "200 OK",
            &[("Content-Type", "application/json"), ("X-Request-Id", "Req-GoLdEn-1")],
            Framing::Length,
            &[br#"{"id":"chatcmpl-g","object":"chat.completion","choices":[{"message":{"role":"assistant","#.to_vec(), br#""content":"ok"}}]}"#.to_vec()],
        ),
        http("ok_with_error_body", "POST", "/v1/chat/completions", &[], r#"{"model":"gpt-x"}"#, "200 OK", JSON_HEADERS, Framing::Length, &[br#"{"error":{"message":"model retired","code":"model_not_found"}}"#.to_vec()]),
        http(
            "rate_limited_429",
            "POST",
            "/v1/chat/completions",
            &[],
            CHAT_STREAM,
            "429 Too Many Requests",
            &[("Content-Type", "application/json"), ("Retry-After", "7")],
            Framing::Length,
            &[br#"{"error":{"message":"quota exceeded","type":"rate_limit_error"}}"#.to_vec()],
        ),
        http("cpa_502", "POST", "/v1/chat/completions", &[], CHAT_STREAM, "502 Bad Gateway", JSON_HEADERS, Framing::Length, &[br#"{"error":{"message":"unknown provider for model id-privado-01","type":"server_error"}}"#.to_vec()]),
        http("models_get", "GET", "/v1/models", &[("Accept", "application/json")], "", "200 OK", JSON_HEADERS, Framing::Length, &[models.into_bytes()]),
        http(
            "planted_credentials_http",
            "POST",
            "/v1/chat/completions",
            &[("Authorization", &planted_auth)],
            &planted_body,
            "200 OK",
            SSE_HEADERS,
            Framing::Chunked,
            &sse(&[&format!("data: {{\"session_token\":\"{}\"}}\n\n", PLANTED[2]), "data: [DONE]\n\n"]),
        ),
    ]
}

#[derive(Clone, Copy)]
enum End {
    Close,
    ClientCancel,
    UpstreamEof,
}

struct Ws {
    rng: Rng,
    c2s: Option<Deflater>,
    s2c: Option<Deflater>,
    early: Vec<u8>,
    steps: Vec<Value>,
    messages: Vec<Value>,
}

const C2S: &str = "c2s";
const S2C: &str = "s2c";

impl Ws {
    fn frame(&mut self, dir: &str, fin: bool, rsv1: bool, code: u8, payload: &[u8]) -> Vec<u8> {
        let mask = (dir == C2S).then(|| self.rng.mask());
        encode_frame(fin, rsv1, code, mask, payload)
    }

    fn push(&mut self, dir: &str, frame: Vec<u8>, early: bool) {
        if early {
            self.early.extend(frame);
        } else {
            self.steps.push(json!({ "dir": dir, "frame": b64(&frame) }));
        }
    }

    fn message(&mut self, dir: &str, code: u8, payload: &[u8]) {
        self.messages
            .push(json!({ "dir": dir, "opcode": code, "payload": b64(payload) }));
    }

    /// A data message, compressed when negotiated, split in `fragments` frames, with a ping of the same
    /// direction between fragments when `ping_between`.
    fn data(&mut self, dir: &str, code: u8, payload: &[u8], fragments: usize, ping_between: bool) {
        self.data_at(dir, code, payload, fragments, ping_between, false);
    }

    fn data_at(
        &mut self,
        dir: &str,
        code: u8,
        payload: &[u8],
        fragments: usize,
        ping_between: bool,
        early: bool,
    ) {
        let deflater = if dir == C2S {
            &mut self.c2s
        } else {
            &mut self.s2c
        };
        let (wire, rsv1) = match deflater {
            Some(deflater) => (deflater.compress(payload), true),
            None => (payload.to_vec(), false),
        };
        let fragments = fragments.max(1);
        let size = wire.len().div_ceil(fragments).max(1);
        let mut parts: Vec<&[u8]> = wire.chunks(size).collect();
        parts.resize(fragments.max(parts.len()), &[]);
        let last = parts.len() - 1;
        for (i, part) in parts.into_iter().enumerate() {
            let code = if i == 0 { code } else { opcode::CONTINUATION };
            let frame = self.frame(dir, i == last, rsv1 && i == 0, code, part);
            self.push(dir, frame, early);
            if ping_between && i != last {
                self.control(dir, opcode::PING, b"hb");
            }
        }
        self.message(dir, code, payload);
    }

    fn control(&mut self, dir: &str, code: u8, payload: &[u8]) {
        let frame = self.frame(dir, true, false, code, payload);
        self.push(dir, frame, false);
        self.message(dir, code, payload);
    }

    fn text(&mut self, dir: &str, text: &str) {
        self.data(dir, opcode::TEXT, text.as_bytes(), 1, false);
    }

    fn close(&mut self, dir: &str, code: u16, reason: &str) {
        let mut payload = code.to_be_bytes().to_vec();
        payload.extend_from_slice(reason.as_bytes());
        self.control(dir, opcode::CLOSE, &payload);
    }
}

fn ws_golden(
    name: &str,
    seed: u64,
    deflate: Option<Deflate>,
    auth: Option<&str>,
    end: End,
    build: impl FnOnce(&mut Ws),
) -> Value {
    let mut ws = Ws {
        rng: Rng(seed),
        c2s: deflate.map(|d| Deflater::new(d.client_no_context_takeover)),
        s2c: deflate.map(|d| Deflater::new(d.server_no_context_takeover)),
        early: Vec::new(),
        steps: Vec::new(),
        messages: Vec::new(),
    };
    build(&mut ws);
    let offer = if deflate.is_some() {
        "Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits\r\n"
    } else {
        ""
    };
    let auth = auth
        .map(|value| format!("Authorization: {value}\r\n"))
        .unwrap_or_default();
    let request = format!(
        "GET /v1/responses?golden={name} HTTP/1.1\r\nHost: {HOST}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
Sec-WebSocket-Key: {WS_KEY}\r\nSec-WebSocket-Version: 13\r\n{offer}OpenAI-Beta: responses_websockets=2026-02-06\r\n{auth}\r\n"
    );
    let accepted = match deflate {
        None => String::new(),
        Some(d) => format!(
            "Sec-WebSocket-Extensions: permessage-deflate{}{}\r\n",
            if d.client_no_context_takeover {
                "; client_no_context_takeover"
            } else {
                ""
            },
            if d.server_no_context_takeover {
                "; server_no_context_takeover"
            } else {
                ""
            },
        ),
    };
    let switching = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {WS_ACCEPT}\r\n{accepted}\r\n"
    );
    let end = match end {
        End::Close => "close",
        End::ClientCancel => "client_cancel",
        End::UpstreamEof => "upstream_eof",
    };
    json!({
        "name": name,
        "kind": "ws",
        "request": b64(request.as_bytes()),
        "switching_head": switching,
        "permessage_deflate": deflate.is_some(),
        "early": b64(&ws.early),
        "steps": ws.steps,
        "end": end,
        "messages": ws.messages,
    })
}

/// One Codex-wire turn as omp plays it over a socket (D05 §9.4: `response.create` first).
#[allow(clippy::too_many_arguments)]
fn codex_turn(
    ws: &mut Ws,
    name: &str,
    turn: usize,
    deltas: usize,
    fragment: bool,
    ping: bool,
    planted: bool,
) {
    let previous = if turn > 0 {
        format!(",\"previous_response_id\":\"resp_{name}_{}\"", turn - 1)
    } else {
        String::new()
    };
    let key = if planted {
        format!(",\"api_key\":\"{}\"", PLANTED[1])
    } else {
        String::new()
    };
    ws.text(C2S, &format!(
        "{{\"type\":\"response.create\",\"model\":\"claude-sonnet-5-5\",\"input\":[{{\"role\":\"user\",\"content\":\"turn {turn} of {name}\"}}]{previous}{key}}}"
    ));
    let token = if planted {
        format!(",\"session_token\":\"{}\"", PLANTED[2])
    } else {
        String::new()
    };
    ws.text(S2C, &format!("{{\"type\":\"response.created\",\"response\":{{\"id\":\"resp_{name}_{turn}\",\"status\":\"in_progress\"}}{token}}}"));
    for d in 0..deltas {
        let delta = format!(
            "{{\"type\":\"response.output_text.delta\",\"item_id\":\"msg_{turn}\",\"delta\":\"palabra {d} repetida repetida \"}}"
        );
        if fragment && d == deltas / 2 {
            ws.data(S2C, opcode::TEXT, delta.as_bytes(), 3, ping);
        } else {
            ws.text(S2C, &delta);
        }
        if ping && d == 0 {
            ws.control(S2C, opcode::PING, b"keepalive");
            ws.control(C2S, opcode::PONG, b"keepalive");
        }
    }
    ws.text(S2C, &format!(
        "{{\"type\":\"response.completed\",\"response\":{{\"id\":\"resp_{name}_{turn}\",\"status\":\"completed\",\"usage\":{{\"input_tokens\":{},\"output_tokens\":{deltas}}}}}}}",
        40 + turn
    ));
}

fn ws_goldens() -> Vec<Value> {
    let mut out = Vec::new();
    for i in 0..12usize {
        let name = format!("ws_codex_{i:02}");
        let deflate = match i % 3 {
            0 => None,
            1 => Some(Deflate::default()),
            _ => Some(Deflate {
                client_no_context_takeover: i % 2 == 0,
                server_no_context_takeover: i % 2 == 1,
            }),
        };
        let (turns, deltas, fragment, ping) = (1 + i % 2, 3 + i % 5, i % 4 == 1, i % 3 == 2);
        out.push(ws_golden(
            &name,
            1000 + i as u64,
            deflate,
            None,
            End::Close,
            |ws| {
                for turn in 0..turns {
                    codex_turn(ws, &name, turn, deltas, fragment, ping, false);
                }
                ws.close(C2S, 1000, "");
                ws.close(S2C, 1000, "");
            },
        ));
    }
    out.push(ws_golden(
        "ws_large_binary_64bit_length",
        2001,
        None,
        None,
        End::Close,
        |ws| {
            let big: Vec<u8> = (0..70_000u32)
                .map(|i| (i.wrapping_mul(131) % 256) as u8)
                .collect();
            ws.data(C2S, opcode::BINARY, &big[..300], 1, false);
            ws.data(S2C, opcode::BINARY, &big, 1, false);
            ws.close(C2S, 1000, "done");
            ws.close(S2C, 1000, "done");
        },
    ));
    out.push(ws_golden("ws_large_deflate_fragmented", 2002, Some(Deflate::default()), None, End::Close, |ws| {
        let text = format!("{{\"type\":\"response.output_text.delta\",\"delta\":\"{}\"}}", "texto largo comprimible ".repeat(4000));
        ws.text(C2S, "{\"type\":\"response.create\",\"model\":\"claude-sonnet-5-5\",\"input\":\"largo\"}");
        ws.data(S2C, opcode::TEXT, text.as_bytes(), 4, true);
        ws.close(C2S, 1000, "");
        ws.close(S2C, 1000, "");
    }));
    for (suffix, seed, deflate) in [("a", 3001, None), ("b", 3002, Some(Deflate::default()))] {
        let name = format!("ws_cancelled_mid_stream_{suffix}");
        out.push(ws_golden(&name, seed, deflate, None, End::ClientCancel, |ws| {
            ws.text(C2S, "{\"type\":\"response.create\",\"model\":\"claude-sonnet-5-5\",\"input\":\"cancel me\"}");
            ws.text(S2C, "{\"type\":\"response.created\",\"response\":{\"id\":\"resp_cancel\"}}");
            ws.text(S2C, "{\"type\":\"response.output_text.delta\",\"delta\":\"uno \"}");
            ws.text(S2C, "{\"type\":\"response.output_text.delta\",\"delta\":\"dos \"}");
        }));
    }
    for (suffix, seed, deflate) in [
        ("a", 4001, None),
        (
            "b",
            4002,
            Some(Deflate {
                client_no_context_takeover: true,
                server_no_context_takeover: true,
            }),
        ),
    ] {
        let name = format!("ws_upstream_error_{suffix}");
        out.push(ws_golden(&name, seed, deflate, None, End::UpstreamEof, |ws| {
            ws.text(C2S, "{\"type\":\"response.create\",\"model\":\"claude-sonnet-5-5\",\"input\":\"fail\"}");
            ws.text(S2C, "{\"type\":\"response.created\",\"response\":{\"id\":\"resp_err\"}}");
            ws.text(S2C, "{\"type\":\"error\",\"error\":{\"type\":\"server_error\",\"code\":\"upstream_error\",\"message\":\"anthropic returned 529 overloaded\"}}");
            ws.close(S2C, 1011, "upstream error");
        }));
    }
    out.push(ws_golden(
        "ws_upstream_eof_without_close",
        5001,
        None,
        None,
        End::UpstreamEof,
        |ws| {
            codex_turn(
                ws,
                "ws_upstream_eof_without_close",
                0,
                2,
                false,
                false,
                false,
            );
        },
    ));
    out.push(ws_golden(
        "ws_frames_right_after_101",
        6001,
        Some(Deflate::default()),
        None,
        End::Close,
        |ws| {
            ws.data_at(
                S2C,
                opcode::TEXT,
                b"{\"type\":\"session.created\",\"session\":{\"id\":\"sess_early\"}}",
                1,
                false,
                true,
            );
            codex_turn(ws, "ws_frames_right_after_101", 0, 3, false, false, false);
            ws.close(C2S, 1000, "");
            ws.close(S2C, 1000, "");
        },
    ));
    out.push(ws_golden(
        "ws_mixed_text_binary_control",
        7001,
        None,
        None,
        End::Close,
        |ws| {
            ws.text(C2S, "");
            ws.data(C2S, opcode::BINARY, &[0, 1, 2, 3, 255], 2, true);
            ws.control(C2S, opcode::PING, b"");
            ws.control(S2C, opcode::PONG, b"");
            ws.data(S2C, opcode::BINARY, &[9; 126], 1, false);
            ws.text(S2C, "{\"type\":\"rate_limits.updated\",\"rate_limits\":[]}");
            ws.close(C2S, 1001, "going away");
            ws.close(S2C, 1001, "going away");
        },
    ));
    let auth = format!("Bearer {}", PLANTED[0]);
    out.push(ws_golden(
        "ws_planted_credentials",
        8001,
        Some(Deflate::default()),
        Some(&auth),
        End::Close,
        |ws| {
            codex_turn(ws, "ws_planted_credentials", 0, 2, false, false, true);
            ws.close(C2S, 1000, "");
            ws.close(S2C, 1000, "");
        },
    ));
    out
}
