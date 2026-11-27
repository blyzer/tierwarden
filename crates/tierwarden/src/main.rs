//! `tierwarden`: for F0 (D01 §A4), a byte-faithful `Legacy` proxy on a side port in front of CLIProxyAPI.
//!
//! omp points at `--listen` (`:8318`); everything is forwarded to `--upstream` (CPA, `:8317`). Reversal is
//! pointing omp back at `:8317`.

use std::error::Error;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::Parser;
use tokio::net::TcpListener;
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;
use tw_http::{LegacyExecutor, LimitResponse};
use tw_record::Recorder;
use tw_upstream::{ConnectRetry, LegacyUpstream};

/// Byte-faithful Legacy proxy in front of CLIProxyAPI (F0).
#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Address the clients (omp) talk to.
    #[arg(long, default_value = "127.0.0.1:8318")]
    listen: SocketAddr,
    /// CLIProxyAPI address served as Legacy.
    #[arg(long, default_value = "127.0.0.1:8317")]
    upstream: SocketAddr,
    /// Status of the limit response when CPA stays unreachable: 503 or 429 (D01 U7).
    #[arg(long, default_value_t = 503)]
    limit_status: u16,
    /// `Retry-After` of the limit response, in seconds.
    #[arg(long, default_value_t = 5)]
    retry_after: u32,
    /// Pause between connection attempts to CPA, in milliseconds.
    #[arg(long, default_value_t = 250)]
    connect_retry_interval_ms: u64,
    /// No connection attempt to CPA starts later than this after the first one, in milliseconds.
    #[arg(long, default_value_t = 5000)]
    connect_retry_budget_ms: u64,
    /// On shutdown, how long in-flight streams may take to finish, in seconds.
    #[arg(long, default_value_t = 30)]
    drain_secs: u64,
    /// Record every exchange (G12) into this local directory (0700, files 0600, refused inside a git work
    /// tree). Credentials are replaced before writing; the files still hold prompts: never publish them.
    #[arg(long, value_name = "DIR")]
    record: Option<PathBuf>,
    /// U7 test only: answer every request with the limit response without contacting CPA.
    #[arg(long)]
    inject_limit: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    match run(Args::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!("{err}");
            ExitCode::FAILURE
        }
    }
}

async fn run(args: Args) -> Result<(), Box<dyn Error>> {
    if args.listen == args.upstream {
        return Err(format!(
            "--listen and --upstream are both {}: the proxy would loop",
            args.listen
        )
        .into());
    }
    let limit = LimitResponse::new(args.limit_status, args.retry_after)?;
    let upstream = LegacyUpstream::new(args.upstream).with_retry(ConnectRetry {
        interval: Duration::from_millis(args.connect_retry_interval_ms),
        budget: Duration::from_millis(args.connect_retry_budget_ms),
    });
    let mut executor = LegacyExecutor::new(upstream, limit).with_inject_limit(args.inject_limit);
    if args.inject_limit {
        warn!(
            status = args.limit_status,
            retry_after = args.retry_after,
            "U7 mode: every request gets the limit response"
        );
    }
    if let Some(dir) = &args.record {
        let recorder = Recorder::open(dir)?;
        info!(dir = %recorder.dir().display(), "recording exchanges (G12)");
        executor = executor.with_recorder(recorder);
    }
    let listener = TcpListener::bind(args.listen)
        .await
        .map_err(|err| format!("cannot listen on {}: {err}", args.listen))?;
    info!(listen = %args.listen, upstream = %args.upstream, limit_status = args.limit_status, "tierwarden legacy proxy listening");
    tw_http::serve(
        listener,
        executor,
        shutdown_signal(),
        Duration::from_secs(args.drain_secs),
    )
    .await?;
    Ok(())
}

/// Ctrl-C, or SIGTERM from launchd.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = term.recv() => {}
                }
                return;
            }
            Err(err) => warn!(%err, "cannot listen for SIGTERM; only Ctrl-C stops the proxy"),
        }
    }
    if let Err(err) = tokio::signal::ctrl_c().await {
        warn!(%err, "cannot listen for Ctrl-C");
        std::future::pending::<()>().await;
    }
}
