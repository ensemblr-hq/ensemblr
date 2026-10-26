//! Builder C (phase 16): the Workspace lease (ADR 0113; Concierge ADR
//! 0077), on the server's turn lease through [`crate::sync::port::SyncPort`].
//! This Machine claims a Workspace the first time it changes it here,
//! keeps the lease while idle and renews it, and gives it up only for a
//! Hand-over once idle: last part, events pushed, then the release. A
//! request a non-holder can't run waits (a message, parked in order) or is
//! refused with `workspace_elsewhere` ([`intercept`]); a lost lease keeps
//! this Machine's later changes as an Orphaned ref.
//!
//! - `machine`: the lease's states and the one task per Workspace that
//!   renews, releases, asks and restores, generic over [`host::Host`] so
//!   its tests run on fakes with a paused clock;
//! - `host`: what the machine asks of the daemon ([`Shared`]'s);
//! - `guard`: which requests change a Workspace;
//! - `fold`: each Workspace's [`ensemblr_core::sync::WorkspaceSync`],
//!   folded again only for the Subjects new events touched;
//! - `busy`: what keeps a Workspace busy, and the feed that follows it;
//! - `parked`: the messages that wait for the lease, and the held flag;
//! - `view`: what the sync feed shows of each Workspace.

mod busy;
mod fold;
mod guard;
mod host;
mod machine;
pub(crate) mod parked;
mod view;

use std::collections::BTreeMap;
use std::sync::Arc;

use ensemblr_core::{MachineId, WorkspaceId};
use ensemblr_protocol::{
    Busy, Failure, Request, Response, SyncFailure, SyncResponse, WorkspaceSyncView,
};
use tokio::sync::watch;

use self::host::Daemon;
use crate::shared::Shared;
use crate::sync::port::SyncPort as _;

pub(crate) use self::fold::Folded;

/// What keeps each busy Workspace busy; one that isn't listed is idle.
pub(crate) type BusyWorkspaces = BTreeMap<WorkspaceId, Vec<Busy>>;

/// Each Workspace's lease while the daemon runs.
#[derive(Debug)]
pub(crate) struct Leases {
    busy: watch::Sender<BusyWorkspaces>,
    table: machine::Table,
    folds: fold::Folds,
}

impl Default for Leases {
    fn default() -> Self {
        Self {
            busy: watch::Sender::new(BusyWorkspaces::new()),
            table: machine::Table::default(),
            folds: fold::Folds::default(),
        }
    }
}

impl Leases {
    /// `workspace`'s sync as its events say now.
    pub(crate) fn folded(&self, shared: &Shared, workspace: WorkspaceId) -> Folded {
        self.folds.of(shared, workspace)
    }

    /// The id this Machine's own events carry.
    pub(crate) fn stream(&self, shared: &Shared) -> Option<MachineId> {
        self.folds.stream(shared)
    }
}

/// The answer to `request` when the lease decides it, before it is
/// routed: a message parked for the lease, or `workspace_elsewhere` for a
/// run script, a terminal, a checkpoint restore, an archive or a restore
/// another Machine holds the Workspace for. `None` lets it through; a
/// change this Machine makes first claims the lease.
pub(crate) async fn intercept(
    shared: &Arc<Shared>,
    request: &Request,
) -> Option<Result<Response, Failure>> {
    let change = guard::of(shared, request)?;
    if !syncs(shared) {
        return None;
    }
    machine::guard(&Daemon(Arc::clone(shared)), change).await
}

/// Follows which Workspaces are busy: a turn, a queued message, a run or
/// setup script, a compute-queue job (terminals don't count).
pub(crate) fn idle_changes(shared: &Shared) -> watch::Receiver<BusyWorkspaces> {
    shared.sync.leases.busy.subscribe()
}

/// Every Workspace's lease, Orphaned refs and Collaborators, for the
/// feed. A Hand-over another Machine asked for since wakes the lease of
/// the Workspace it asks for.
pub(crate) fn views(shared: &Shared) -> Vec<WorkspaceSyncView> {
    view::all(shared)
}

/// `workspace`'s lease, Orphaned refs and Collaborators.
pub(crate) fn view_of(shared: &Shared, workspace: WorkspaceId) -> WorkspaceSyncView {
    view::one(shared, workspace)
}

/// Tells the lease of `workspace` to look again: the push loop calls it on
/// `TurnEnded`, so a Machine that waits claims at once, and a round on the
/// Workspaces whose events it took in.
pub(crate) fn nudge(shared: &Shared, workspace: WorkspaceId) {
    shared.sync.leases.table.wake(workspace);
}

/// Another Machine took the lease of the Workspace `turn` names, as the
/// push socket says: the views name it, with its Account's address when it
/// is a Collaborator's, and the lease looks again.
pub(crate) fn taken_elsewhere(shared: &Shared, turn: &ensemblr_sync::wire::TurnInfo) {
    shared
        .sync
        .leases
        .table
        .remember(&crate::sync::port::Holder {
            machine: turn.machine,
            name: turn.machine_name.clone(),
            email: turn.email.clone(),
        });
    nudge(shared, WorkspaceId::from_uuid(turn.task));
    crate::sync::feed::workspaces_changed(shared);
}

/// `Sync(Workspace)` once this Machine asked for `workspace`'s lease.
#[expect(
    clippy::unused_async,
    reason = "`sync::handle` awaits each part's answer; the asking runs in the lease's task"
)]
pub(crate) async fn move_here(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    stop_work: bool,
) -> Result<Response, Failure> {
    known(shared, workspace)?;
    machine::ask(&Daemon(Arc::clone(shared)), workspace, stop_work)?;
    Ok(answer(shared, workspace))
}

/// `Sync(Workspace)` once this Machine stopped asking and dropped the
/// parked messages.
#[expect(
    clippy::unused_async,
    reason = "`sync::handle` awaits each part's answer"
)]
pub(crate) async fn keep_it_there(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    known(shared, workspace)?;
    machine::keep_it_there(&Daemon(Arc::clone(shared)), workspace);
    Ok(answer(shared, workspace))
}

/// Claims again the leases this Machine held when it stopped, and starts
/// following what keeps each Workspace busy.
pub(crate) fn started(shared: &Arc<Shared>) {
    busy::follow(shared);
    machine::started(&Daemon(Arc::clone(shared)));
}

/// Whether leases work now: signed in, and sending.
fn syncs(shared: &Shared) -> bool {
    host::syncs(port(shared).status())
}

/// The Sync server, through the engine.
fn port(shared: &Shared) -> &impl crate::sync::port::SyncPort {
    &shared.sync.engine
}

/// `Ok(())` when this Machine is signed in and knows `workspace`, here or
/// from another Machine's events.
fn known(shared: &Shared, workspace: WorkspaceId) -> Result<(), Failure> {
    if !syncs(shared) {
        return Err(Failure::Sync(SyncFailure::NotSignedIn));
    }
    let here = shared.state.records().workspaces.contains_key(&workspace);
    if here || shared.sync.leases.folded(shared, workspace).known {
        Ok(())
    } else {
        Err(Failure::Sync(SyncFailure::Unknown {
            id: workspace.to_string(),
        }))
    }
}

/// `Sync(Workspace)` with `workspace`'s view as it is now.
fn answer(shared: &Shared, workspace: WorkspaceId) -> Response {
    Response::Sync(SyncResponse::Workspace {
        workspace: view::one(shared, workspace),
    })
}
