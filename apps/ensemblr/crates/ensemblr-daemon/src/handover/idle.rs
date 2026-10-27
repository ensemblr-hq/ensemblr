//! The idle-part timer (plan §2.5.2, §9 Q3): ten seconds after a Workspace
//! goes idle ([`crate::lease::idle_changes`]: no turn, no queued message,
//! no run or setup script, no compute-queue job), a part goes up, if this
//! Machine holds its lease, the Workspace changed since its last part, and
//! another Ensemblr Machine or a Collaborator could take it. Then a
//! Machine that takes the lease after this one went to sleep starts from
//! here. Nothing polls: the timer sleeps until the next Workspace is due.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::WorkspaceId;
use tokio::time::Instant;

use super::{PartReason, port, rows, store_part};
use crate::shared::Shared;
use crate::sync::port::SyncPort as _;

/// How long a Workspace stays idle before its part goes up.
const IDLE_AFTER: Duration = Duration::from_secs(10);

/// Which Workspaces are due a part, and when.
#[derive(Debug, Default)]
pub(super) struct Due {
    busy: BTreeSet<WorkspaceId>,
    at: BTreeMap<WorkspaceId, Instant>,
}

impl Due {
    /// `busy` keeps those Workspaces busy now: one that left it is due
    /// [`IDLE_AFTER`] from `now`, and one in it isn't due.
    pub(super) fn changed(&mut self, busy: BTreeSet<WorkspaceId>, now: Instant) {
        for idle in self.busy.difference(&busy) {
            self.at.insert(*idle, now + IDLE_AFTER);
        }
        for working in &busy {
            self.at.remove(working);
        }
        self.busy = busy;
    }

    /// When the next one is due.
    pub(super) fn next(&self) -> Option<Instant> {
        self.at.values().min().copied()
    }

    /// The ones due by `now`, no longer due.
    pub(super) fn take_ready(&mut self, now: Instant) -> Vec<WorkspaceId> {
        let ready: Vec<_> = self
            .at
            .iter()
            .filter(|(_, at)| **at <= now)
            .map(|(workspace, _)| *workspace)
            .collect();
        for workspace in &ready {
            self.at.remove(workspace);
        }
        ready
    }
}

/// Starts the timer, which stops with the daemon.
pub(super) fn start(shared: &Arc<Shared>) {
    let mut busy = crate::lease::idle_changes(shared);
    let weak = Arc::downgrade(shared);
    let task = tokio::spawn(async move {
        let mut due = Due::default();
        due.changed(
            busy.borrow_and_update().keys().copied().collect(),
            Instant::now(),
        );
        loop {
            let next = due.next();
            tokio::select! {
                changed = busy.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    let now = busy.borrow_and_update().keys().copied().collect();
                    due.changed(now, Instant::now());
                }
                () = tokio::time::sleep_until(next.unwrap_or_else(Instant::now)), if next.is_some() => {
                    for workspace in due.take_ready(Instant::now()) {
                        let Some(shared) = weak.upgrade() else {
                            return;
                        };
                        part(&shared, workspace).await;
                    }
                }
            }
        }
    });
    shared.state.keep_task(task.abort_handle());
}

/// Writes `workspace`'s idle part, when it is worth one.
async fn part(shared: &Arc<Shared>, workspace: WorkspaceId) {
    if !port(shared).others() {
        return;
    }
    match rows::row(shared, workspace) {
        Ok(row) if row.lease_held => {}
        _ => return,
    }
    if let Err(error) = store_part(shared, workspace, PartReason::Idle).await {
        tracing::warn!(%error, %workspace, "couldn't store an idle part");
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::time::Duration;

    use ensemblr_core::WorkspaceId;
    use tokio::time::Instant;

    use super::{Due, IDLE_AFTER};

    #[test]
    fn a_workspace_is_due_ten_seconds_after_it_goes_idle_unless_it_works_again() {
        let (one, two) = (
            WorkspaceId::from_uuid(uuid::Uuid::now_v7()),
            WorkspaceId::from_uuid(uuid::Uuid::now_v7()),
        );
        let start = Instant::now();
        let mut due = Due::default();
        due.changed(BTreeSet::from([one, two]), start);
        assert_eq!(due.next(), None);

        due.changed(BTreeSet::from([two]), start);
        assert_eq!(due.next(), Some(start + IDLE_AFTER));
        assert_eq!(due.take_ready(start + Duration::from_secs(9)), []);

        due.changed(BTreeSet::new(), start + Duration::from_secs(5));
        due.changed(BTreeSet::from([two]), start + Duration::from_secs(6));
        assert_eq!(due.take_ready(start + IDLE_AFTER), vec![one]);
        assert_eq!(due.next(), None);
        assert_eq!(due.take_ready(start + Duration::from_secs(60)), []);
    }
}
