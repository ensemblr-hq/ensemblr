//! Restarting the daemon when a client asks (ADR 0025).
//!
//! An upgraded binary only replaces the running daemon when the daemon
//! stops, and nothing stops it unasked: package managers and the AppImage
//! installer leave a running daemon alone. A client that sees the daemon is
//! older than itself asks it to restart, and the daemon exits with
//! [`EXIT_STATUS`] once it may, which its service manager reads as a reason
//! to start it again.

use std::future::pending;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::sleep;

/// How the daemon exits when it stops to be restarted: `EX_TEMPFAIL`. It is
/// not zero, so `Restart=on-failure` in the systemd unit starts the new
/// binary; a launchd agent with `KeepAlive` does the same.
pub const EXIT_STATUS: u8 = 75;

/// How often a restart that waits looks at the Tasks again.
const POLL: Duration = Duration::from_millis(500);

/// Time for the answer to the request that asked to reach its client before
/// the connections close.
const ANSWER_GRACE: Duration = Duration::from_millis(300);

/// What was asked of the daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plan {
    /// Nothing: it runs on.
    Stay,
    /// Restart once no Task is working or waiting for an answer.
    WhenIdle,
    /// Restart at once.
    Now,
}

/// The restart a client asked for, if any.
#[derive(Debug)]
pub(crate) struct Restart {
    plan: watch::Sender<Plan>,
    /// How often a wait looks at the Tasks again.
    poll: Duration,
}

impl Restart {
    pub(crate) fn new() -> Self {
        Self::polling_every(POLL)
    }

    fn polling_every(poll: Duration) -> Self {
        Self {
            plan: watch::Sender::new(Plan::Stay),
            poll,
        }
    }

    /// Asks for a restart. Asking again keeps what was asked, except that
    /// `now` replaces a wait.
    pub(crate) fn request(&self, now: bool) {
        self.plan.send_modify(|plan| {
            *plan = match (*plan, now) {
                (_, true) | (Plan::Now, false) => Plan::Now,
                (Plan::Stay | Plan::WhenIdle, false) => Plan::WhenIdle,
            };
        });
    }

    /// Withdraws a restart that waits. One already due isn't recalled.
    pub(crate) fn cancel(&self) {
        self.plan.send_if_modified(|plan| {
            let waiting = *plan == Plan::WhenIdle;
            if waiting {
                *plan = Plan::Stay;
            }
            waiting
        });
    }

    /// Completes once a restart has been asked for and the Tasks allow it.
    /// `busy` says how many Tasks are working or waiting for an answer.
    pub(crate) async fn due(&self, busy: impl Fn() -> usize + Send) {
        let mut plan = self.plan.subscribe();
        loop {
            let current = *plan.borrow_and_update();
            match current {
                Plan::Now => break,
                Plan::WhenIdle if busy() == 0 => break,
                Plan::WhenIdle => {
                    tokio::select! {
                        _ = plan.changed() => {}
                        () = sleep(self.poll) => {}
                    }
                }
                Plan::Stay => {
                    if plan.changed().await.is_err() {
                        // The sender lives in `self`, so this can't happen.
                        pending::<()>().await;
                    }
                }
            }
        }
        sleep(ANSWER_GRACE).await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use tokio::time::timeout;

    use super::Restart;

    const POLL: Duration = Duration::from_millis(10);
    /// Long enough for several polls, short enough to keep the tests quick.
    const WAIT: Duration = Duration::from_millis(250);

    fn restart() -> Restart {
        Restart::polling_every(POLL)
    }

    fn busy(count: &Arc<AtomicUsize>) -> impl Fn() -> usize + Send + use<> {
        let count = Arc::clone(count);
        move || count.load(Ordering::Relaxed)
    }

    #[tokio::test]
    async fn nothing_is_due_until_someone_asks() {
        let restart = restart();

        assert!(timeout(WAIT, restart.due(|| 0)).await.is_err());
    }

    #[tokio::test]
    async fn a_restart_that_waits_is_due_once_the_tasks_are_done() {
        let restart = restart();
        let tasks = Arc::new(AtomicUsize::new(2));
        restart.request(false);

        let early = timeout(WAIT, restart.due(busy(&tasks))).await;
        tasks.store(0, Ordering::Relaxed);
        let late = timeout(Duration::from_secs(5), restart.due(busy(&tasks))).await;

        assert!(early.is_err(), "it didn't wait for the Tasks");
        assert!(late.is_ok(), "it didn't notice the Tasks were done");
    }

    #[tokio::test]
    async fn restarting_now_doesnt_wait_for_the_tasks() {
        let restart = restart();
        restart.request(false);
        restart.request(true);

        assert!(
            timeout(Duration::from_secs(5), restart.due(|| 5))
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn asking_again_without_now_doesnt_undo_now() {
        let restart = restart();
        restart.request(true);
        restart.request(false);

        assert!(
            timeout(Duration::from_secs(5), restart.due(|| 5))
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn a_cancelled_wait_is_never_due_but_a_restart_now_isnt_recalled() {
        let waiting = restart();
        waiting.request(false);
        waiting.cancel();
        let now = restart();
        now.request(true);
        now.cancel();

        assert!(timeout(WAIT, waiting.due(|| 0)).await.is_err());
        assert!(timeout(Duration::from_secs(5), now.due(|| 5)).await.is_ok());
    }
}
