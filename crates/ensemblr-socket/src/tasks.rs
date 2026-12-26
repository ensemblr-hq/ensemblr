//! The tasks a daemon starts and keeps no handle of, so that a stopping
//! daemon can drop them with what they hold (ADR 0273).

use std::future::Future;

use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// A daemon's detached tasks. A clone is the same set, so a task may take the
/// daemon's state while it is spawned from it.
#[derive(Clone, Debug, Default)]
pub struct Tasks(CancellationToken);

impl Tasks {
    /// Runs `task` on the current runtime until it ends or [`Tasks::end`]
    /// drops it. The handle gives what `task` returned, `None` if it was
    /// dropped first.
    ///
    /// # Panics
    ///
    /// Outside a tokio runtime.
    pub fn spawn<T: Send + 'static>(
        &self,
        task: impl Future<Output = T> + Send + 'static,
    ) -> JoinHandle<Option<T>> {
        tokio::spawn(self.0.clone().run_until_cancelled_owned(task))
    }

    /// Drops every task, with what it holds, as soon as the runtime reaches
    /// it. One spawned afterwards never runs.
    pub fn end(&self) {
        self.0.cancel();
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending;
    use std::sync::Arc;

    use super::*;

    #[tokio::test]
    async fn ending_drops_what_a_task_holds_and_runs_no_new_one() {
        let tasks = Tasks::default();
        let held = Arc::new(());
        let taken = Arc::clone(&held);
        let waiting = tasks.spawn(async move {
            pending::<()>().await;
            drop(taken);
        });

        tasks.end();

        assert_eq!(waiting.await.unwrap(), None);
        assert_eq!(Arc::strong_count(&held), 1);
        assert_eq!(tasks.spawn(async {}).await.unwrap(), None);
    }
}
