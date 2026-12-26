//! How both apps' UIs reach the tokio runtime their client runs on
//! (Concierge's `runtime.rs`, shared so it has one definition).
//!
//! GPUI has executors of its own, and each app's client needs tokio's
//! reactor and timers, so the client's work runs on a small tokio runtime
//! the app starts, and GPUI awaits the results. A tokio `JoinHandle` and
//! channel receiver are plain futures, so GPUI's executor can wait on them.

use std::future::Future;

use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::mpsc;

/// How many threads the runtime gets. A UI talks to one daemon over one
/// socket; two is plenty.
const WORKERS: usize = 2;

/// Starts the runtime, whose threads are named `thread_name`.
///
/// # Errors
///
/// When the runtime's threads can't be started.
pub fn start(thread_name: &str) -> std::io::Result<Runtime> {
    Builder::new_multi_thread()
        .worker_threads(WORKERS)
        .thread_name(thread_name)
        .enable_all()
        .build()
}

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

    /// Runs `pump` on the runtime and hands back what it sends. `pump` is
    /// dropped as soon as the receiver is, even while it waits for
    /// something to send, so what it holds (a subscription, a connection)
    /// goes with it.
    pub fn forward<T, F>(
        &self,
        pump: impl FnOnce(mpsc::UnboundedSender<T>) -> F,
    ) -> mpsc::UnboundedReceiver<T>
    where
        T: Send + 'static,
        F: Future<Output = ()> + Send + 'static,
    {
        let (sender, receiver) = mpsc::unbounded_channel();
        let listening = sender.clone();
        let pump = pump(sender);
        self.handle.spawn(async move {
            tokio::select! {
                () = listening.closed() => {}
                () = pump => {}
            }
        });
        receiver
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::runtime::Handle;
    use tokio::sync::oneshot;

    use super::Io;

    #[tokio::test]
    async fn a_pump_waiting_to_send_stops_once_its_receiver_is_dropped() {
        let io = Io::new(Handle::current());
        let (alive, stopped) = oneshot::channel::<()>();
        let feed = io.forward::<(), _>(move |_sender| async move {
            let _alive = alive;
            std::future::pending::<()>().await;
        });
        drop(feed);
        let ended = tokio::time::timeout(Duration::from_secs(60), stopped).await;
        assert!(
            matches!(ended, Ok(Err(_))),
            "the pump outlived its receiver"
        );
    }
}
