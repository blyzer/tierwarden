//! G12 recording (D01 §A4 «Grabación», D05 §5 P11 and §9.5).
//!
//! - [`redact`]: credentials out of headers, URIs, bodies and WebSocket messages, applied **before writing**.
//! - [`ws`]: passive WebSocket decoder (masking, fragments, `permessage-deflate` with one inflate state per
//!   direction). It reads a copy of the tunneled bytes; it never takes part in the live copy.
//! - [`capture`]: per-exchange capture files in a local directory (0700, files 0600) outside any git work
//!   tree, fed through a bounded tap that never makes the live path wait.

pub mod capture;
pub mod redact;
pub mod ws;

pub use capture::{BodyDir, Recorder, RequestHead, Tap};
