//! The one deadline queue every Workspace's refresh waits in (plan §2.6,
//! the reading of ADR 0108 in the contracts' departure 12): one timer for
//! the whole daemon, deadlines from the tiers rounded up to 5 s
//! boundaries so Workspaces due together refresh together, at most one
//! deadline per Workspace, the earliest asked for.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use ensemblr_core::WorkspaceId;
use tokio::time::Instant;

/// What the tiers' deadlines round up to.
pub(super) const ROUND: Duration = Duration::from_secs(5);

/// The deadlines.
#[derive(Debug)]
pub(super) struct Queue {
    /// What rounding counts from.
    origin: Instant,
    order: BTreeSet<(Instant, WorkspaceId)>,
    due: HashMap<WorkspaceId, Instant>,
}

impl Queue {
    /// Nothing due; rounding counts from now.
    pub(super) fn new() -> Self {
        Self {
            origin: Instant::now(),
            order: BTreeSet::new(),
            due: HashMap::new(),
        }
    }

    /// `at`, rounded up to the next boundary.
    pub(super) fn round(&self, at: Instant) -> Instant {
        let since = at.saturating_duration_since(self.origin).as_millis();
        let step = ROUND.as_millis();
        let rounded = since.div_ceil(step) * step;
        self.origin + Duration::from_millis(u64::try_from(rounded).unwrap_or(u64::MAX))
    }

    /// `workspace` is due at `at`, unless it is due sooner already. Whether
    /// that changed its deadline.
    pub(super) fn schedule(&mut self, workspace: WorkspaceId, at: Instant) -> bool {
        match self.due.get(&workspace) {
            Some(due) if *due <= at => false,
            Some(due) => {
                self.order.remove(&(*due, workspace));
                self.insert(workspace, at);
                true
            }
            None => {
                self.insert(workspace, at);
                true
            }
        }
    }

    fn insert(&mut self, workspace: WorkspaceId, at: Instant) {
        self.order.insert((at, workspace));
        self.due.insert(workspace, at);
    }

    /// When the next Workspace is due.
    pub(super) fn next(&self) -> Option<Instant> {
        self.order.first().map(|(at, _)| *at)
    }

    /// Takes every Workspace due by `now`, the earliest first.
    pub(super) fn pop_due(&mut self, now: Instant) -> Vec<WorkspaceId> {
        let mut popped = Vec::new();
        while let Some(&(at, workspace)) = self.order.first()
            && at <= now
        {
            self.order.remove(&(at, workspace));
            self.due.remove(&workspace);
            popped.push(workspace);
        }
        popped
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::Instant;

    use super::Queue;
    use crate::hub::tests::workspace_id;

    #[tokio::test(start_paused = true)]
    async fn deadlines_round_up_to_five_seconds_so_workspaces_due_together_pop_together() {
        let queue = Queue::new();
        let start = Instant::now();

        assert_eq!(
            queue.round(start + Duration::from_secs(31)),
            start + Duration::from_secs(35)
        );
        assert_eq!(
            queue.round(start + Duration::from_secs(30)),
            start + Duration::from_secs(30)
        );
        assert_eq!(
            queue.round(start + Duration::from_millis(1)),
            start + Duration::from_secs(5)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_workspace_keeps_its_earliest_deadline_and_pops_once() {
        let mut queue = Queue::new();
        let now = Instant::now();
        let (one, two) = (workspace_id(1), workspace_id(2));

        assert!(queue.schedule(one, now + Duration::from_secs(30)));
        assert!(!queue.schedule(one, now + Duration::from_secs(120)));
        assert!(queue.schedule(one, now + Duration::from_secs(10)));
        assert!(queue.schedule(two, now + Duration::from_secs(30)));
        assert_eq!(queue.next(), Some(now + Duration::from_secs(10)));

        assert_eq!(queue.pop_due(now + Duration::from_secs(9)), []);
        assert_eq!(queue.pop_due(now + Duration::from_secs(30)), [one, two]);
        assert_eq!(queue.next(), None);
    }
}
