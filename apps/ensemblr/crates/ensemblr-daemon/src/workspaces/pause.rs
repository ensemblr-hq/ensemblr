//! A test's pause inside a Workspace creation, the start of its Session or
//! a rename of its branch.

use std::sync::Arc;

use crate::shared::Shared;

/// Where a test's [`Pause`] stops a creation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PauseAt {
    /// After planning, before taking the Project's git lock.
    #[default]
    BeforeLock,
    /// After the worktree is made and the lock released.
    AfterMake,
    /// After an issue pickup's Workspace is recorded.
    AfterRecord,
    /// After a Session is recorded, before its Harness starts.
    BeforeHarness,
    /// After git renamed a Workspace's branch, before the record says so.
    BranchRenamed,
}

/// A test's rendezvous with a creation: the creation says it reached the
/// pause, then waits to be let go.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pause {
    /// Where the creation stops.
    pub(crate) at: PauseAt,
    /// Notified by the creation when it stops.
    pub(crate) reached: Arc<tokio::sync::Notify>,
    /// Notified by the test to let the creation go on.
    pub(crate) resume: Arc<tokio::sync::Notify>,
}

/// Stops a creation at the test's [`Pause`], if one is set.
///
/// # Arguments
///
/// * `shared` - the daemon's state, holding the pause.
/// * `at` - where the creation is now; a pause set for elsewhere stays.
pub(crate) async fn pause_for_test(shared: &Shared, at: PauseAt) {
    let pause = shared.creation_pause.lock().ok().and_then(|mut slot| {
        if slot.as_ref().is_some_and(|pause| pause.at == at) {
            slot.take()
        } else {
            None
        }
    });
    if let Some(pause) = pause {
        pause.reached.notify_one();
        pause.resume.notified().await;
    }
}
