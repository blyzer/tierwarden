//! Accept loop, per-connection HTTP/1 service and graceful shutdown with drain (D05 §5 P6).

use std::convert::Infallible;
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};
use tracing::{debug, info, warn};

use crate::legacy::LegacyExecutor;

/// How long shutdown waits for in-flight responses and WebSocket tunnels (D05 §5 P6: «hasta 30 s»).
pub const DEFAULT_DRAIN_TIMEOUT: Duration = Duration::from_secs(30);

/// Held by every connection task and every WebSocket tunnel; shutdown waits until all are dropped.
#[derive(Clone)]
pub(crate) struct DrainGuard(#[allow(dead_code)] mpsc::Sender<()>);

/// Serves `executor` on `listener` until `shutdown` resolves.
///
/// Then it stops accepting, asks every connection to finish its current response and close, and waits up
/// to `drain` for responses and WebSocket tunnels still in flight. Returns once drained or timed out.
pub async fn serve<F>(
    listener: TcpListener,
    executor: LegacyExecutor,
    shutdown: F,
    drain: Duration,
) -> io::Result<()>
where
    F: Future<Output = ()>,
{
    let executor = Arc::new(executor);
    let (guard_tx, mut drained) = mpsc::channel::<()>(1);
    let guard = DrainGuard(guard_tx);
    let (stop_tx, stop_rx) = watch::channel(false);
    let mut shutdown = pin!(shutdown);

    loop {
        tokio::select! {
            () = &mut shutdown => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, peer)) => {
                    let task = serve_connection(stream, peer, executor.clone(), guard.clone(), stop_rx.clone());
                    tokio::spawn(task);
                }
                Err(error) => {
                    // EMFILE and friends: back off instead of spinning on the error.
                    warn!(%error, "accept failed");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            },
        }
    }

    drop(listener);
    let _ = stop_tx.send(true);
    drop(guard);
    info!(?drain, "shutting down: draining in-flight streams");
    match tokio::time::timeout(drain, drained.recv()).await {
        Ok(_) => info!("drained"),
        Err(_) => warn!(?drain, "drain timed out; remaining streams are cut"),
    }
    Ok(())
}

async fn serve_connection(
    stream: TcpStream,
    peer: SocketAddr,
    executor: Arc<LegacyExecutor>,
    guard: DrainGuard,
    mut stop: watch::Receiver<bool>,
) {
    if let Err(error) = stream.set_nodelay(true) {
        debug!(%peer, %error, "could not set TCP_NODELAY on the client socket");
    }
    let service = service_fn(move |req| {
        let executor = executor.clone();
        let guard = guard.clone();
        async move { Ok::<_, Infallible>(executor.handle(req, guard).await) }
    });
    // Byte fidelity (D01 §A4): header case kept, and no `Date` of our own: CPA sends its `Date` on regular
    // responses and none on its `101`, so adding one would change CPA's head.
    let connection = http1::Builder::new()
        .preserve_header_case(true)
        .auto_date_header(false)
        .serve_connection(TokioIo::new(stream), service)
        .with_upgrades();
    let mut connection = pin!(connection);
    let result = tokio::select! {
        result = connection.as_mut() => result,
        // `wait_for` returns a non-`Send` borrow: drop it inside the block.
        () = async { let _ = stop.wait_for(|stopping| *stopping).await; } => {
            connection.as_mut().graceful_shutdown();
            connection.await
        }
    };
    if let Err(error) = result {
        debug!(%peer, %error, "client connection ended with an error");
    }
}
