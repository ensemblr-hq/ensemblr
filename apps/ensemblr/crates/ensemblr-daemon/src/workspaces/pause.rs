//! A test's pause inside a Workspace creation, the start of its Session, a
//! rename of its branch or an automatic archive.

use std::sync::Arc;

use crate::shared::Shared;

/// Where a test's [`Pause`] stops a creation or a rename.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PauseAt {
    /// After planning, before taking the Project's git lock.
    #[default]
    BeforeLock,
    /// After the worktree is made and the lock released.
    AfterMake,
    /// After an issue pickup's Workspace is recorded.
    AfterRecord,
    /// Before a recorded arrival copies its files.
    BeforeArrivalCopy,
    /// After setup exits, before its mark and pending journal settle.
    SetupSettling,
    /// Before a Session is recorded, once its Workspace's tab order is held.
    BeforeSession,
    /// After a Session is recorded, before its Harness starts.
    BeforeHarness,
    /// After git renamed a Workspace's branch, before the record says so.
    BranchRenamed,
    /// Once the engine found a pickup's Workspace may go, before it is
    /// reserved and looked at again.
    BeforeArchive,
    /// Once a reserved pickup's Workspace passed the slow checks, before the
    /// last look.
    BeforeLastLook,
    /// Once a send passed its checks, before it reaches the Session's actor.
    AfterSendChecks,
    /// Before the daemon waits for what was already on its way to a Session.
    Settling,
}

/// A test's rendezvous with a creation or a rename: it says it reached the
/// pause, then waits to be let go.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pause {
    /// Where it stops.
    pub(crate) at: PauseAt,
    /// Notified when it stops.
    pub(crate) reached: Arc<tokio::sync::Notify>,
    /// Notified by the test to let it go on.
    pub(crate) resume: Arc<tokio::sync::Notify>,
}

/// Stops a creation or a rename at the test's [`Pause`], if one is set.
///
/// # Arguments
///
/// * `shared` - the daemon's state, holding the pause.
/// * `at` - where the caller is now; a pause set for elsewhere stays.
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
