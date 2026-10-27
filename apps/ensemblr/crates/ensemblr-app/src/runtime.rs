//! The tokio runtime `ensemblr-client` and the tray run on, as Concierge's
//! (`concierge-app`'s `runtime.rs`).
//!
//! GPUI has executors of its own, and `ensemblr-client` needs tokio's
//! reactor and timers, so the client's work runs on a small tokio runtime
//! and GPUI awaits the results. A tokio `JoinHandle` and channel receiver
//! are plain futures, so GPUI's executor can wait on them. Snapshots and
//! view tests run no runtime at all (phase 7 §4.2).

pub(crate) use ensemblr_runtime::Io;
use tokio::runtime::{Builder, Runtime};

/// How many threads the runtime gets. The app talks to one daemon over one
/// socket; two is plenty.
const WORKERS: usize = 2;

/// Starts the runtime.
///
/// # Errors
///
/// When the runtime's threads can't be started.
pub(crate) fn start() -> std::io::Result<Runtime> {
    Builder::new_multi_thread()
        .worker_threads(WORKERS)
        .thread_name("ensemblr-io")
        .enable_all()
        .build()
}
