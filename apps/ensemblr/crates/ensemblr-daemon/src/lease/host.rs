//! What the lease machine asks of the daemon around it, as a trait so its
//! tests run it on fakes with a paused clock (the plan's §4.3): the Sync
//! server through the port, the hand-over's parts, what keeps a Workspace
//! busy, its events and its local rows. [`Shared`] is the daemon's.

use std::future::Future;
use std::sync::Arc;

use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::message::Message;
use ensemblr_core::sync::{BundleRecord, SyncEvent};
use ensemblr_core::{MachineId, SessionId, WorkspaceId};
use ensemblr_protocol::{Busy, Failure, SyncStatus};

use super::fold::Folded;
use super::machine::Table;
use super::{busy, parked, stand_in};
use crate::handover::{self, Applied, HandoverError, PartReason};
use crate::shared::Shared;
use crate::sync::port::SyncPort;

/// The most of a Machine's name the server keeps (Q13).
const NAME_MAX: usize = 64;

/// Whether leases work in `status`: signed in to a server that keeps the
/// apps apart, and sending. Otherwise every Workspace's work runs here.
pub(crate) const fn syncs(status: SyncStatus) -> bool {
    matches!(
        status,
        SyncStatus::Syncing | SyncStatus::Synced { .. } | SyncStatus::Offline { .. }
    )
}

/// What the lease machine needs around it; cheap to clone, as each task
/// it starts keeps one.
pub(crate) trait Host: Clone + Send + Sync + 'static {
    /// The Sync server.
    fn port(&self) -> &impl SyncPort;

    /// Each Workspace's lease.
    fn table(&self) -> &Table;

    /// This Machine's id on the server, once signed in.
    fn me(&self) -> Option<MachineId> {
        self.port().this_machine()
    }

    /// The id this Machine's own events carry.
    fn stream(&self) -> Option<MachineId>;

    /// This Machine's name, as a Hand-over names it to the holder.
    fn name(&self) -> String;

    /// `workspace`'s sync as its events say now.
    fn folded(&self, workspace: WorkspaceId) -> Folded;

    /// Records `event` on `workspace`'s Subject.
    fn record(&self, workspace: WorkspaceId, event: SyncEvent);

    /// What keeps `workspace` busy now.
    fn busy(&self, workspace: WorkspaceId) -> impl Future<Output = Vec<Busy>> + Send;

    /// Stops `workspace`'s turns and run scripts.
    fn stop_work(&self, workspace: WorkspaceId) -> impl Future<Output = ()> + Send;

    /// Writes a part of `workspace` and its event (the hand-over's).
    fn store_part(
        &self,
        workspace: WorkspaceId,
        reason: PartReason,
    ) -> impl Future<Output = Result<Option<BundleRecord>, HandoverError>> + Send;

    /// Brings `workspace` here from its newest parts (the hand-over's).
    fn apply_latest(
        &self,
        workspace: WorkspaceId,
    ) -> impl Future<Output = Result<Applied, HandoverError>> + Send;

    /// Keeps this Machine's changes to `workspace` as an Orphaned ref (the
    /// hand-over's).
    fn keep_orphan(
        &self,
        workspace: WorkspaceId,
    ) -> impl Future<Output = Result<Option<String>, HandoverError>> + Send;

    /// The Workspaces whose lease this Machine held, with its number.
    fn held(&self) -> Vec<(WorkspaceId, u64)>;

    /// Notes whether this Machine holds `workspace`'s lease, and its number.
    fn set_held(&self, workspace: WorkspaceId, lease: Option<u64>);

    /// Parks `message` for `session` until `workspace`'s lease is here.
    fn park(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        message: &Message,
    ) -> Result<(), Failure>;

    /// Drops what was parked for `workspace`: how many.
    fn drop_parked(&self, workspace: WorkspaceId) -> usize;

    /// Sends the messages that waited for `workspace`'s lease, in order.
    fn replay(&self, workspace: WorkspaceId) -> impl Future<Output = ()> + Send;

    /// Tells the sync feed's subscribers the Workspaces' views again.
    fn changed(&self);

    /// Runs `task` until it ends or the daemon stops.
    fn spawn(&self, task: impl Future<Output = ()> + Send + 'static);
}

/// The daemon, as the lease machine's host.
#[derive(Debug, Clone)]
pub(crate) struct Daemon(pub(crate) Arc<Shared>);

impl Host for Daemon {
    fn port(&self) -> &impl SyncPort {
        stand_in::port(&self.0)
    }

    fn table(&self) -> &Table {
        &self.0.sync.leases.table
    }

    fn stream(&self) -> Option<MachineId> {
        self.0.sync.leases.folds.stream(&self.0)
    }

    fn name(&self) -> String {
        let uname = rustix::system::uname();
        let host = uname.nodename().to_string_lossy();
        let suffix = " (Ensemblr)";
        let host: String = host
            .chars()
            .take(NAME_MAX.saturating_sub(suffix.len()))
            .collect();
        format!("{host}{suffix}")
    }

    fn folded(&self, workspace: WorkspaceId) -> Folded {
        self.0.sync.leases.folds.of(&self.0, workspace)
    }

    fn record(&self, workspace: WorkspaceId, event: SyncEvent) {
        let event = WorkspaceEvent::Sync(event);
        let recorded =
            self.0
                .state
                .store()
                .record(events::WORKSPACE, workspace.uuid(), &event, |_| Ok(()));
        if let Err(error) = recorded {
            tracing::error!(%error, %workspace, "couldn't record a lease event");
        }
    }

    async fn busy(&self, workspace: WorkspaceId) -> Vec<Busy> {
        busy::of(&self.0, workspace).await
    }

    async fn stop_work(&self, workspace: WorkspaceId) {
        busy::stop(&self.0, workspace).await;
    }

    async fn store_part(
        &self,
        workspace: WorkspaceId,
        reason: PartReason,
    ) -> Result<Option<BundleRecord>, HandoverError> {
        handover::store_part(&self.0, workspace, reason).await
    }

    async fn apply_latest(&self, workspace: WorkspaceId) -> Result<Applied, HandoverError> {
        handover::apply_latest(&self.0, workspace).await
    }

    async fn keep_orphan(&self, workspace: WorkspaceId) -> Result<Option<String>, HandoverError> {
        handover::keep_orphan(&self.0, workspace).await
    }

    fn held(&self) -> Vec<(WorkspaceId, u64)> {
        parked::held(&self.0)
    }

    fn set_held(&self, workspace: WorkspaceId, lease: Option<u64>) {
        parked::set_held(&self.0, workspace, lease);
    }

    fn park(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        message: &Message,
    ) -> Result<(), Failure> {
        parked::park(&self.0, workspace, session, message)
            .map_err(|error| crate::workspaces::internal(&error))
    }

    fn drop_parked(&self, workspace: WorkspaceId) -> usize {
        parked::drop_all(&self.0, workspace)
    }

    async fn replay(&self, workspace: WorkspaceId) {
        parked::replay(&self.0, workspace).await;
    }

    fn changed(&self) {
        crate::sync::feed::workspaces_changed(&self.0);
    }

    fn spawn(&self, task: impl Future<Output = ()> + Send + 'static) {
        let task = tokio::spawn(task);
        self.0.state.keep_task(task.abort_handle());
    }
}
