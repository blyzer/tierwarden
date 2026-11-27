//! Upstream clients of tierwarden.
//!
//! For now only the `Legacy` connection to CLIProxyAPI (CPA): D01 §A4 «Contrato de Legacy» and D05 §5 P1/P6.
//! Native upstream clients (`UpstreamClient` over reqwest) arrive with the first native route.

mod legacy;

pub use legacy::{ConnectRetry, LegacyUpstream, NotSent, SendError};
