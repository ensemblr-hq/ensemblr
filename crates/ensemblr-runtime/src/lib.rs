//! How both apps' UIs reach the tokio runtime their client runs on
//! (Concierge's `runtime.rs`, shared so it has one definition).
//!
//! GPUI has executors of its own, and each app's client needs tokio's
//! reactor and timers, so the client's work runs on a small tokio runtime
//! the app starts, and GPUI awaits the results. A tokio `JoinHandle` and
//! channel receiver are plain futures, so GPUI's executor can wait on them.

use std::future::Future;

use tokio::runtime::Handle;
use tokio::sync::mpsc;

/// Runs futures on the runtime for the UI. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Io {
    handle: Handle,
}

impl Io {
    #[must_use]
    pub const fn new(handle: Handle) -> Self {
        Self { handle }
    }

    /// The runtime, for what needs its handle itself, such as the tray.
    #[must_use]
    pub const fn handle(&self) -> &Handle {
        &self.handle
    }

    /// Runs `future` on the runtime. The future this returns resolves to
    /// its output from any executor, or to `None` when the runtime shut
    /// down or `future` panicked.
    pub fn run<F>(&self, future: F) -> impl Future<Output = Option<F::Output>> + use<F>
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
    pub fn forward<T, F>(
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
