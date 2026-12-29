//! What a pickup's block is done with (ADR 0283): a Workspace none of whose
//! issues it still finds marked is archived when nothing in it works, nothing
//! would be lost and the user hasn't taken it over. All of that is looked at
//! again with the Workspace held, so a message, a Move, a later run or a change
//! of the selected Machine that comes first wins.

mod free;
mod left;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ensemblr_core::{MoveId, ProjectId, WorkspaceId};
use ensemblr_protocol::WorkState;
use tokio::sync::OwnedMutexGuard;
use tokio::task::JoinHandle;
use tokio::time::Instant;

pub(super) use self::free::could_be_free;
use self::left::Left;
pub(super) use self::left::sessions_of;
use crate::automation::permit::permit;
use crate::fleet::runner;
use crate::moves::hold;
use crate::shared::Shared;
use crate::state::Held;
use crate::{environment, sessions, workspaces};

/// Starts an archive for each Workspace of `project` that its block is done
/// with and that looks free to go. Each runs on its own, since an archive
/// script may take minutes.
///
/// Starts none until the daemon has run for `Config::first_archive_after`: at
/// its first tick no app has connected yet, so it can't tell which Workspace
/// the user has open.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project, on a Machine that may run automations now.
///
/// # Returns
///
/// The tasks started.
pub(in crate::automation) fn archive_unmarked(
    shared: &Arc<Shared>,
    project: ProjectId,
) -> Vec<JoinHandle<()>> {
    if shared.automations.monotonic() < shared.config.first_archive_after {
        return Vec::new();
    }
    left::unmarked(shared, project)
        .into_iter()
        .filter(|left| free::looks_free(shared, left))
        .map(|left| tokio::spawn(archive(Arc::clone(shared), left)))
        .collect()
}

/// A Workspace held as a Move holds it (ADR 0194), so nothing can start in it
/// or move it until this is dropped.
struct Reserved {
    shared: Arc<Shared>,
    workspace: WorkspaceId,
    hold: MoveId,
}

impl Reserved {
    /// Holds `workspace`; `None` when a Move holds it already.
    fn take(shared: &Arc<Shared>, workspace: WorkspaceId) -> Option<Self> {
        let id = MoveId::from_uuid(uuid::Uuid::now_v7());
        let held = Held {
            mv: id,
            to: environment::facts(shared).environment,
            before: WorkState::Ready,
            package: None,
            touched: Instant::now(),
        };
        hold::hold(shared, workspace, held).ok()?;
        Some(Self {
            shared: Arc::clone(shared),
            workspace,
            hold: id,
        })
    }
}

impl Drop for Reserved {
    /// Lets the Workspace go.
    fn drop(&mut self) {
        hold::release(&self.shared, self.workspace, self.hold);
    }
}

/// What [`reserve`] keeps for the archive: the hold, which lasts through it,
/// then the Project's gate and the Fleet's turn, which end with the last look.
type Kept = (Reserved, OwnedMutexGuard<()>, runner::Turn);

/// Archives the Workspace of `left` if it is still free to go: looked at first
/// as it is, then while it is held, and a last time under its lock. An update
/// waits for it, and one that fails once begun isn't tried again.
async fn archive(shared: Arc<Shared>, left: Left) {
    if !free::is_free(&shared, &left, None).await {
        return;
    }
    #[cfg(test)]
    workspaces::pause::pause_for_test(&shared, workspaces::pause::PauseAt::BeforeArchive).await;
    let Some(_admitted) = shared.updates.admit() else {
        return;
    };
    let Some((reserved, gate, turn)) = reserve(&shared, &left).await else {
        return;
    };
    let (project, workspace, block) = (left.by.project, left.workspace, left.by.automation);
    let (hold, began) = (reserved.hold, AtomicBool::new(false));
    let last_look = || {
        let _held = (gate, turn);
        let go = may_go(&shared, &left, hold);
        began.store(go, Ordering::Relaxed);
        go
    };
    match workspaces::archive_if(&shared, workspace, last_look).await {
        Ok(_) => tracing::info!(
            %project,
            %workspace,
            %block,
            "archived a pickup's Workspace: none of its issues is marked any more"
        ),
        Err(failure) if began.load(Ordering::Relaxed) => {
            shared.automations.archive_failed(workspace);
            tracing::warn!(%project, %workspace, %failure, "couldn't archive a pickup's Workspace");
        }
        Err(failure) => {
            tracing::debug!(%project, %workspace, %failure, "left a pickup's Workspace for later");
        }
    }
}

/// Holds the Workspace of `left` and, only if it is still free to go, held,
/// answers the hold with the Project's gate and the Fleet's turn, taken in that
/// order.
async fn reserve(shared: &Arc<Shared>, left: &Left) -> Option<Kept> {
    let gate = shared.automations.gate(left.by.project).lock_owned().await;
    let reserved = Reserved::take(shared, left.workspace)?;
    for session in sessions_of(shared, left.workspace) {
        sessions::settled(shared, session).await;
    }
    if !left::still_unmarked(shared, left)
        || !free::is_free(shared, left, Some(reserved.hold)).await
    {
        return None;
    }
    #[cfg(test)]
    workspaces::pause::pause_for_test(shared, workspaces::pause::PauseAt::BeforeLastLook).await;
    let turn = runner::turn(shared, Some(left.by.project)).await.ok()?;
    Some((reserved, gate, turn))
}

/// Whether the Workspace of `left`, held as `hold` and locked, may go this
/// instant: whether its block may still run here, then what memory alone can
/// say of it, asked again. What the user did since the slow checks wins, so
/// the in-memory look comes last: the block's check reads the checkout and the
/// store, and an app may open the Workspace while it waits on them.
fn may_go(shared: &Shared, left: &Left, hold: MoveId) -> bool {
    let (project, block) = (left.by.project, left.by.automation);
    left::declared(shared, left.by)
        .is_some_and(|approved| permit(shared, project, block, Some(approved)).is_ok())
        && !shared.automations.has_failed_to_archive(left.workspace)
        && free::untaken_and_at_rest(shared, left, Some(hold))
}
