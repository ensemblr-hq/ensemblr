//! The tokio runtime `ensemblr-client` and the tray run on, as Concierge's
//! (`concierge-app`'s `runtime.rs`).
//!
//! GPUI has executors of its own, and `ensemblr-client` needs tokio's
//! reactor and timers, so the client's work runs on a small tokio runtime
//! and GPUI awaits the results. A tokio `JoinHandle` and channel receiver
//! are plain futures, so GPUI's executor can wait on them. Snapshots and
//! view tests run no runtime at all (phase 7 §4.2).

use std::future::Future;

use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::mpsc;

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

/// Runs futures on the runtime for the UI. Cheap to clone.
#[derive(Debug, Clone)]
pub(crate) struct Io {
    handle: Handle,
}

impl Io {
    pub(crate) const fn new(handle: Handle) -> Self {
        Self { handle }
    }

    /// The runtime, for what needs its handle itself, such as the tray.
    pub(crate) const fn handle(&self) -> &Handle {
        &self.handle
    }

    /// Runs `future` on the runtime. The future this returns resolves to
    /// its output from any executor, or to `None` when the runtime shut
    /// down or `future` panicked.
    pub(crate) fn run<F>(&self, future: F) -> impl Future<Output = Option<F::Output>> + use<F>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        let task = self.handle.spawn(future);
        async move {
            task.await
                .inspect_err(|error| tracing::error!(%error, "background work failed"))
                .ok()
        }
    }

    /// Runs `pump` on the runtime and hands back what it sends. `pump`
    /// should stop once sending fails: nobody is listening any more.
    pub(crate) fn forward<T, F>(
        &self,
        pump: impl FnOnce(mpsc::UnboundedSender<T>) -> F,
    ) -> mpsc::UnboundedReceiver<T>
    where
        T: Send + 'static,
        F: Future<Output = ()> + Send + 'static,
    {
        let (sender, receiver) = mpsc::unbounded_channel();
        self.handle.spawn(pump(sender));
        receiver
    }
}
