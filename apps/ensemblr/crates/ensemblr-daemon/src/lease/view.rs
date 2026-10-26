//! What the sync feed shows of each Workspace: its lease as this Machine
//! sees it, its Orphaned refs and its Collaborators. A Workspace whose
//! lease this Machine never touched shows what its events say: Elsewhere
//! with the Machine that took it last, Free when another Machine let it go,
//! and Here when nothing happened anywhere else.

use std::collections::{BTreeSet, HashMap};

use ensemblr_core::{AccountId, MachineId, WorkspaceId};
use ensemblr_protocol::{
    CollaboratorView, LeaseView, MachineApp, MachineView, OrphanedRef, WorkspaceSyncView,
};

use super::fold::Folded;
use super::machine::{Phase, Snapshot, Table, needs_restore};
use super::{parked, stand_in};
use crate::shared::Shared;
use crate::sync::port::SyncPort as _;

/// What every view reads once.
struct Context<'a> {
    table: &'a Table,
    syncs: bool,
    me: Option<MachineId>,
    stream: Option<MachineId>,
    snapshots: HashMap<WorkspaceId, Snapshot>,
    parked: HashMap<WorkspaceId, u32>,
    pinned: HashMap<AccountId, String>,
    here: BTreeSet<WorkspaceId>,
}

impl<'a> Context<'a> {
    fn of(shared: &'a Shared) -> Self {
        let port = stand_in::port(shared);
        Self {
            table: &shared.sync.leases.table,
            syncs: super::host::syncs(port.status()),
            me: port.this_machine(),
            stream: shared.sync.leases.folds.stream(shared),
            snapshots: shared.sync.leases.table.snapshots(),
            parked: parked::counts(shared).into_iter().collect(),
            pinned: crate::collaborators::pinned(shared),
            here: shared.state.records().workspaces.keys().copied().collect(),
        }
    }

    fn view(&self, workspace: WorkspaceId, folded: &Folded) -> WorkspaceSyncView {
        WorkspaceSyncView {
            workspace,
            lease: self.lease(workspace, folded),
            orphaned: folded
                .sync
                .orphans
                .iter()
                .zip(folded.orphaned_at.iter().copied())
                .map(|(orphan, at)| OrphanedRef {
                    name: orphan.name.clone(),
                    machine: self.table.machine(orphan.machine, folded),
                    at,
                })
                .collect(),
            collaborators: folded
                .sync
                .collaborators
                .iter()
                .map(|(account, collaborator)| CollaboratorView {
                    account: *account,
                    email: collaborator.email.clone(),
                    fingerprint: collaborator.fingerprint.clone(),
                    removed: collaborator.removed,
                    key_changed: self
                        .pinned
                        .get(account)
                        .is_some_and(|pinned| *pinned != collaborator.fingerprint),
                })
                .collect(),
            remote: None,
        }
    }

    fn lease(&self, workspace: WorkspaceId, folded: &Folded) -> LeaseView {
        if !self.syncs {
            return LeaseView::Unsynced;
        }
        let machine = |machine: MachineId| self.table.machine(machine, folded);
        let Some(snapshot) = self.snapshots.get(&workspace) else {
            return self.by_events(workspace, folded);
        };
        if snapshot.unreachable {
            return LeaseView::Unsynced;
        }
        match &snapshot.phase {
            Phase::Held { .. } => LeaseView::Here,
            Phase::Unleased => LeaseView::Unsynced,
            Phase::Releasing { to, .. } => LeaseView::Releasing {
                to: Some(MachineView {
                    name: to.name.clone(),
                    ..machine(to.machine)
                }),
            },
            Phase::Moving { from, .. } => LeaseView::Moving {
                from: from.map(machine),
            },
            Phase::Asking { holder, .. } => LeaseView::Asking {
                holder: holder
                    .as_ref()
                    .map(|holder| holder.machine)
                    .or(folded.sync.holder)
                    .map_or_else(unknown_machine, machine),
                busy: Vec::new(),
                parked: self.parked.get(&workspace).copied().unwrap_or_default(),
            },
            Phase::Elsewhere { holder } => LeaseView::Elsewhere {
                machine: machine(holder.machine),
            },
        }
    }

    /// The lease as the events say, for a Workspace this Machine has no
    /// lease phase for.
    fn by_events(&self, workspace: WorkspaceId, folded: &Folded) -> LeaseView {
        match folded.sync.holder {
            Some(holder) if Some(holder) == self.me => LeaseView::Here,
            Some(holder) => LeaseView::Elsewhere {
                machine: self.table.machine(holder, folded),
            },
            None if !self.here.contains(&workspace)
                || needs_restore(folded, self.stream, self.me) =>
            {
                LeaseView::Free
            }
            None => LeaseView::Here,
        }
    }
}

/// A holder this Machine doesn't know yet.
fn unknown_machine() -> MachineView {
    MachineView {
        id: MachineId::from_uuid(uuid::Uuid::nil()),
        name: String::new(),
        app: MachineApp::Ensemblr,
        email: None,
    }
}

/// Every Workspace this Machine knows, here or from other Machines'
/// events. Wakes the lease of each one this Machine holds that another
/// Machine asked for, so the Hand-over doesn't wait for the next renewal.
pub(crate) fn all(shared: &Shared) -> Vec<WorkspaceSyncView> {
    let context = Context::of(shared);
    let folds: HashMap<WorkspaceId, Folded> =
        shared.sync.leases.folds.all(shared).into_iter().collect();
    let mut ids = context.here.clone();
    ids.extend(folds.keys().copied());
    let empty = Folded::default();
    ids.into_iter()
        .map(|workspace| {
            let folded = folds.get(&workspace).unwrap_or(&empty);
            wake_if_asked(&context, workspace, folded);
            context.view(workspace, folded)
        })
        .collect()
}

/// `workspace`'s view.
pub(crate) fn one(shared: &Shared, workspace: WorkspaceId) -> WorkspaceSyncView {
    let context = Context::of(shared);
    let folded = shared.sync.leases.folds.of(shared, workspace);
    context.view(workspace, &folded)
}

/// Wakes `workspace`'s lease when this Machine holds it and another asked.
fn wake_if_asked(context: &Context<'_>, workspace: WorkspaceId, folded: &Folded) {
    let held = context
        .snapshots
        .get(&workspace)
        .is_some_and(|snapshot| matches!(snapshot.phase, Phase::Held { .. }));
    let asked = folded
        .sync
        .wanted_by
        .as_ref()
        .is_some_and(|ask| Some(ask.machine) != context.me);
    if held && asked {
        context.table.wake(workspace);
    }
}
