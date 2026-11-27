//! tierwarden HTTP front (D05 §5 P1): an own accept loop over hyper's HTTP/1 server and, for F0, the
//! `Legacy` executor that forwards every request to CLIProxyAPI untouched (D01 §A4).
//!
//! With a [`tw_record::Recorder`], every exchange is also captured (G12, D05 §5 P11) through a tap that never
//! makes the live path wait. Native routes (axum `Router`) and `tower` layers are not here yet.

mod legacy;
mod server;
mod tap;

pub use legacy::{InvalidLimitStatus, LegacyBody, LegacyExecutor, LimitResponse};
pub use server::{DEFAULT_DRAIN_TIMEOUT, serve};
pub use tap::TapBody;
