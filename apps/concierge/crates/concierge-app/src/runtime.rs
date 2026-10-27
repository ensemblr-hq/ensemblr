//! The tokio runtime `concierge-client` and the tray run on.
//!
//! GPUI has executors of its own, and `concierge-client` needs tokio's
//! reactor and timers, so the client's work runs on a small tokio runtime
//! and GPUI awaits the results. A tokio `JoinHandle` and channel receiver
//! are plain futures, so GPUI's executor can wait on them.

pub(crate) use ensemblr_runtime::Io;
use tokio::runtime::{Builder, Runtime};

/// How many threads the runtime gets. The UI talks to one daemon over one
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
        .thread_name("concierge-io")
        .enable_all()
        .build()
}
