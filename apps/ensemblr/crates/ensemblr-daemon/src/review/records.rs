//! Each Workspace's review, folded from its `WorkspaceEvent::Review`
//! events (step 0): read once as the daemon starts, then kept current by
//! [`record`], the one way a review event is written.

use std::collections::HashMap;
use std::sync::Mutex;

use ensemblr_core::WorkspaceId;
use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::review::{ReviewEvent, ReviewState};
use ensemblr_protocol::Failure;
use rusqlite::Transaction;

use crate::shared::Shared;
use crate::state::lock;
use crate::store::{Store, StoreError};
use crate::workspaces;

/// Every Workspace's review.
#[derive(Debug, Default)]
pub(crate) struct Records {
    states: Mutex<HashMap<WorkspaceId, ReviewState>>,
}

impl Records {
    /// Folds every review event in `store`; a deleted Workspace's go with
    /// it.
    pub(crate) fn load(&self, store: &Store) {
        let mut states: HashMap<WorkspaceId, ReviewState> = HashMap::new();
        let read = store.each(events::WORKSPACE, |(id, payload)| {
            let workspace = WorkspaceId::from_uuid(id);
            match ensemblr_event::from_json::<WorkspaceEvent>(payload) {
                Ok(WorkspaceEvent::Review(event)) => {
                    let state = states.remove(&workspace).unwrap_or_default();
                    states.insert(workspace, state.fold(&event));
                }
                Ok(WorkspaceEvent::Deleted) => {
                    states.remove(&workspace);
                }
                // `Store::contents` logs what doesn't read.
                Ok(_) | Err(_) => {}
            }
        });
        if let Err(error) = read {
            tracing::error!(%error, "couldn't read the review events; reviews start empty");
        }
        *lock(&self.states) = states;
    }

    /// What `read` makes of `workspace`'s review; an empty one for a
    /// Workspace with none.
    pub(crate) fn read<T>(
        &self,
        workspace: WorkspaceId,
        read: impl FnOnce(&ReviewState) -> T,
    ) -> T {
        let states = lock(&self.states);
        match states.get(&workspace) {
            Some(state) => read(state),
            None => read(&ReviewState::default()),
        }
    }

    /// Replaces `workspace`'s review with what `events` fold to, for a
    /// Workspace whose events arrived through a Move.
    pub(crate) fn rebuild<'a>(
        &self,
        workspace: WorkspaceId,
        events: impl IntoIterator<Item = &'a WorkspaceEvent>,
    ) {
        let state = events
            .into_iter()
            .fold(ReviewState::default(), |state, event| match event {
                WorkspaceEvent::Review(event) => state.fold(event),
                WorkspaceEvent::Deleted => ReviewState::default(),
                _ => state,
            });
        lock(&self.states).insert(workspace, state);
    }

    fn fold(&self, workspace: WorkspaceId, event: &ReviewEvent) {
        let mut states = lock(&self.states);
        let state = states.remove(&workspace).unwrap_or_default();
        states.insert(workspace, state.fold(event));
    }
}

/// Appends `event` about `workspace` to the log, with `local` in the same
/// transaction, then folds it into the Workspace's review.
///
/// # Errors
///
/// What `workspaces::record` refuses.
pub(crate) fn record(
    shared: &Shared,
    workspace: WorkspaceId,
    event: ReviewEvent,
    local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
) -> Result<(), Failure> {
    let event = WorkspaceEvent::Review(event);
    workspaces::record(shared, workspace, &event, local)?;
    if let WorkspaceEvent::Review(event) = &event {
        shared.review.records.fold(workspace, event);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ensemblr_core::events::{self, WorkspaceEvent};
    use ensemblr_core::review::todo::Todo;
    use ensemblr_core::review::{ReviewEvent, TodoId};

    use super::Records;
    use crate::hub::tests::workspace_id;
    use crate::store::Store;

    #[test]
    fn a_workspaces_review_folds_from_the_log_until_it_is_deleted() {
        let places = tempfile::tempdir().unwrap();
        let mut store = Store::open(&places.path().join("ensemblr.db")).unwrap();
        let todo = TodoId::from_uuid(workspace_id(9).uuid());
        let added = WorkspaceEvent::Review(ReviewEvent::TodoAdded {
            todo,
            text: "changelog".to_owned(),
        });
        for (workspace, event) in [(1, &added), (2, &added), (2, &WorkspaceEvent::Deleted)] {
            store
                .record(
                    events::WORKSPACE,
                    workspace_id(workspace).uuid(),
                    event,
                    |_| Ok(()),
                )
                .unwrap();
        }
        let records = Records::default();

        records.load(&store);

        let todos = |n| records.read(workspace_id(n), |state| state.todos.clone());
        assert_eq!(
            todos(1),
            [Todo {
                id: todo,
                text: "changelog".to_owned(),
                done: false,
            }]
        );
        assert_eq!(todos(2), []);
    }
}
