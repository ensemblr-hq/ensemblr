//! What a pickup's block is done with (ADR 0283): a Workspace none of whose
//! issues it still finds marked is archived when nothing in it works, nothing
//! would be lost and the user hasn't taken it over. All of that is looked at
//! again with the Workspace held, so a message, a Move, a later run or a change
//! of the selected Machine that comes first wins. What keeps one is logged once
//! (ADR 0330).

mod free;
mod guard;
mod left;

use std::sync::{Arc, OnceLock};

use ensemblr_core::{MoveId, ProjectId, WorkspaceId};
use ensemblr_protocol::{Failure, WorkState};
use tokio::sync::OwnedMutexGuard;
use tokio::task::JoinHandle;
use tokio::time::Instant;

pub(super) use self::free::could_be_free;
pub(in crate::automation) use self::guard::Guard;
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
        .filter_map(|(left, allowed)| {
            allowed
                .and_then(|()| free::looks_free(shared, &left))
                .map(|()| tokio::spawn(archive(Arc::clone(shared), left)))
                .inspect_err(|guard| log_kept(shared, &left, *guard))
                .ok()
        })
        .collect()
}

/// Logs that `guard` keeps the Workspace of `left`, the first time it does since
/// the daemon started. One that is [`leaving`] isn't kept.
fn log_kept(shared: &Shared, left: &Left, guard: Guard) {
    let (project, workspace, block) = (left.by.project, left.workspace, left.by.automation);
    if !leaving(shared, workspace) && shared.automations.first_kept(workspace, guard) {
        tracing::info!(
            %project,
            %workspace,
            %block,
            "kept a pickup's Workspace its block is done with: {guard}"
        );
    }
}

/// Whether `workspace` is being archived or deleted already, by the user or by an
/// archive that so far only holds it. A Move never goes to the Environment it
/// leaves, so a hold that does is an archive's.
fn leaving(shared: &Shared, workspace: WorkspaceId) -> bool {
    let work = {
        let records = shared.state.records();
        records.workspaces.get(&workspace).map(|entry| entry.work)
    };
    let held_for = shared.state.holds().get(&workspace).map(|held| held.to);
    matches!(work, Some(WorkState::Archiving | WorkState::Deleting))
        || held_for.is_some_and(|to| to == environment::facts(shared).environment)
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
    if let Err(guard) = free::is_free(&shared, &left, None).await {
        return log_kept(&shared, &left, guard);
    }
    #[cfg(test)]
    workspaces::pause::pause_for_test(&shared, workspaces::pause::PauseAt::BeforeArchive).await;
    let Some(_admitted) = shared.updates.admit() else {
        return log_kept(&shared, &left, Guard::Stopping);
    };
    let (reserved, gate, turn) = match reserve(&shared, &left).await {
        Ok(kept) => kept,
        Err(Some(guard)) => return log_kept(&shared, &left, guard),
        Err(None) => return,
    };
    let (project, workspace, block) = (left.by.project, left.workspace, left.by.automation);
    let (hold, looked) = (reserved.hold, OnceLock::new());
    let last_look = || {
        let _held = (gate, turn);
        looked.get_or_init(|| may_go(&shared, &left, hold)).is_ok()
    };
    let archived = workspaces::archive_if(&shared, workspace, last_look).await;
    match (archived, looked.get()) {
        (Ok(_), _) => tracing::info!(
            %project,
            %workspace,
            %block,
            "archived a pickup's Workspace: none of its issues is marked any more"
        ),
        (Err(failure), Some(Ok(()))) => {
            shared.automations.archive_failed(workspace);
            tracing::warn!(%project, %workspace, %failure, "couldn't archive a pickup's Workspace");
        }
        (Err(_), Some(Err(guard))) => {
            drop(reserved);
            log_kept(&shared, &left, *guard);
        }
        (Err(Failure::WorkspaceBusy { .. }), None) => {
            drop(reserved);
            log_kept(&shared, &left, Guard::Busy);
        }
        (Err(failure), None) => {
            tracing::debug!(%project, %workspace, %failure, "left a pickup's Workspace for later");
        }
    }
}

/// Holds the Workspace of `left` and, only if it is still free to go, held,
/// answers the hold with the Project's gate and the Fleet's turn, taken in that
/// order.
///
/// # Errors
///
/// The guard that keeps the Workspace, or `None` when its block is no longer
/// done with it. The hold is let go first.
async fn reserve(shared: &Arc<Shared>, left: &Left) -> Result<Kept, Option<Guard>> {
    let gate = shared.automations.gate(left.by.project).lock_owned().await;
    let reserved = Reserved::take(shared, left.workspace).ok_or(Guard::Moving)?;
    for session in sessions_of(shared, left.workspace) {
        sessions::settled(shared, session).await;
    }
    if !left::still_unmarked(shared, left) {
        return Err(None);
    }
    free::is_free(shared, left, Some(reserved.hold)).await?;
    #[cfg(test)]
    workspaces::pause::pause_for_test(shared, workspaces::pause::PauseAt::BeforeLastLook).await;
    let turn = runner::turn(shared, Some(left.by.project))
        .await
        .map_err(|_held| Guard::BlockOff)?;
    Ok((reserved, gate, turn))
}

/// Whether the Workspace of `left`, held as `hold` and locked, may go this
/// instant: whether its block may still run here, then what memory alone can
/// say of it, asked again. What the user did since the slow checks wins, so
/// the in-memory look comes last: the block's check reads the checkout and the
/// store, and an app may open the Workspace while it waits on them.
///
/// # Errors
///
/// The guard that keeps it.
fn may_go(shared: &Shared, left: &Left, hold: MoveId) -> Result<(), Guard> {
    let (project, block) = (left.by.project, left.by.automation);
    let permitted = left::declared(shared, left.by)
        .is_some_and(|approved| permit(shared, project, block, Some(approved)).is_ok());
    Guard::BlockOff.keeps_if(!permitted)?;
    Guard::ArchiveFailed.keeps_if(shared.automations.has_failed_to_archive(left.workspace))?;
    free::untaken_and_at_rest(shared, left, Some(hold))
}
