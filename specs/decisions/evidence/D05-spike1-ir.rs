// D05 evidence. Cargo deps: serde{derive}, serde_json{raw_value}, postcard{use-std}; edition 2024; run: cargo run --release --offline
use serde::{Deserialize, Serialize};
use std::time::Instant;

// --- 1. postcard compatibility of open-ended JSON in an IR ---
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct WithValue { a: u32, extra: serde_json::Value }
#[derive(Serialize, Deserialize, Debug)]
struct WithRaw { a: u32, extra: Box<serde_json::value::RawValue> }
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct WithBytes { a: u32, extra: Vec<u8> }
#[derive(Serialize, Deserialize, Debug)]
struct Flat { a: u32, #[serde(flatten)] rest: std::collections::BTreeMap<String, u32> }
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct SkipOpt { a: u32, #[serde(skip_serializing_if = "Option::is_none")] b: Option<u32>, c: u32 }

// --- 2. canonical IR stream event + two codecs ---
#[derive(Deserialize)]
struct ChatChunk<'a> { #[serde(borrow)] id: &'a str, #[serde(borrow)] model: &'a str, choices: Vec<Choice<'a>> }
#[derive(Deserialize)]
struct Choice<'a> { index: u32, delta: Delta<'a>, finish_reason: Option<&'a str> }
#[derive(Deserialize)]
struct Delta<'a> { #[serde(borrow, default)] content: Option<std::borrow::Cow<'a, str>> }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
enum Ev { Start { id: String, model: String }, Text { idx: u32, text: String }, Stop { reason: String } }

fn decode_chat(line: &str, out: &mut Vec<Ev>) {
    let c: ChatChunk = serde_json::from_str(line).unwrap();
    for ch in c.choices {
        if let Some(t) = ch.delta.content { if !t.is_empty() { out.push(Ev::Text { idx: ch.index, text: t.into_owned() }); } }
        if let Some(r) = ch.finish_reason { out.push(Ev::Stop { reason: r.to_string() }); }
    }
    let _ = (c.id, c.model);
}
fn encode_claude(ev: &Ev, buf: &mut String) {
    use std::fmt::Write;
    match ev {
        Ev::Start { id, model } => { let _ = write!(buf, "event: message_start\ndata: {{\"type\":\"message_start\",\"message\":{{\"id\":\"{id}\",\"model\":\"{model}\"}}}}\n\n"); }
        Ev::Text { idx, text } => { let t = serde_json::to_string(text).unwrap(); let _ = write!(buf, "event: content_block_delta\ndata: {{\"type\":\"content_block_delta\",\"index\":{idx},\"delta\":{{\"type\":\"text_delta\",\"text\":{t}}}}}\n\n"); }
        Ev::Stop { reason } => { let _ = write!(buf, "event: message_delta\ndata: {{\"type\":\"message_delta\",\"delta\":{{\"stop_reason\":\"{reason}\"}}}}\n\n"); }
    }
}

fn main() {
    println!("== postcard vs open-ended JSON in an IR ==");
    let v = WithValue { a: 1, extra: serde_json::json!({"k":[1,2]}) };
    println!("serde_json::Value  ser: {:?}", postcard::to_stdvec(&v).map(|b| b.len()));
    println!("serde_json::Value  roundtrip: {:?}", postcard::to_stdvec(&v).and_then(|b| postcard::from_bytes::<WithValue>(&b)).map(|_| "ok"));
    let r = WithRaw { a: 1, extra: serde_json::value::RawValue::from_string("{\"k\":[1,2]}".into()).unwrap() };
    println!("RawValue           roundtrip: {:?}", postcard::to_stdvec(&r).and_then(|b| postcard::from_bytes::<WithRaw>(&b)).map(|_| "ok"));
    let b = WithBytes { a: 1, extra: br#"{"k":[1,2]}"#.to_vec() };
    println!("Vec<u8> raw json   roundtrip: {:?}", postcard::to_stdvec(&b).and_then(|x| postcard::from_bytes::<WithBytes>(&x)).map(|y| y == b));
    let f = Flat { a: 1, rest: [("x".into(), 2)].into() };
    println!("#[serde(flatten)]  roundtrip: {:?}", postcard::to_stdvec(&f).and_then(|x| postcard::from_bytes::<Flat>(&x)).map(|_| "ok"));
    let s = SkipOpt { a: 1, b: None, c: 3 };
    println!("skip_serializing_if roundtrip: {:?}", postcard::to_stdvec(&s).and_then(|x| postcard::from_bytes::<SkipOpt>(&x)).map(|y| y == s));
    let ev = Ev::Text { idx: 0, text: "hola".into() };
    let bytes = postcard::to_stdvec(&ev).unwrap();
    println!("IR Ev::Text postcard bytes={} roundtrip={:?}", bytes.len(), postcard::from_bytes::<Ev>(&bytes).map(|e| e == ev));

    println!("== per-chunk cost (release), OpenAI chat chunk -> IR -> Claude SSE ==");
    let line = r#"{"id":"chatcmpl-9f3a2b1c","object":"chat.completion.chunk","created":1767000000,"model":"gpt-5.6-sol","system_fingerprint":"fp_abc123","choices":[{"index":0,"delta":{"content":" la respuesta del modelo llega en fragmentos pequeños"},"logprobs":null,"finish_reason":null}]}"#;
    let n = 2_000_000u32;
    // passthrough baseline: validate JSON syntactically only
    let t0 = Instant::now(); let mut acc = 0usize;
    for _ in 0..n { let _v: serde::de::IgnoredAny = serde_json::from_str(line).unwrap(); acc += 1; }
    let pass = t0.elapsed().as_nanos() as f64 / n as f64;
    // decode to IR
    let t0 = Instant::now(); let mut out = Vec::with_capacity(4);
    for _ in 0..n { out.clear(); decode_chat(line, &mut out); acc += out.len(); }
    let dec = t0.elapsed().as_nanos() as f64 / n as f64;
    // decode+encode
    let t0 = Instant::now(); let mut s = String::with_capacity(512);
    for _ in 0..n { out.clear(); s.clear(); decode_chat(line, &mut out); for e in &out { encode_claude(e, &mut s); } acc += s.len(); }
    let full = t0.elapsed().as_nanos() as f64 / n as f64;
    // decode+postcard roundtrip of IR (extension hop payload)
    let t0 = Instant::now();
    for _ in 0..n { out.clear(); decode_chat(line, &mut out); for e in &out { let b = postcard::to_stdvec(e).unwrap(); let e2: Ev = postcard::from_bytes(&b).unwrap(); acc += matches!(e2, Ev::Text{..}) as usize; } }
    let hop = t0.elapsed().as_nanos() as f64 / n as f64;
    println!("chunk bytes={}  validate-only={:.0} ns  decode->IR={:.0} ns  decode+encode(Claude SSE)={:.0} ns  decode+postcard hop={:.0} ns  (acc {acc})", line.len(), pass, dec, full, hop);
    println!("at 7 req/s x ~50 chunks/s/req = 350 chunks/s -> cpu share of 1 core for decode+encode: {:.5}%", 350.0*full/1e9*100.0);
}
