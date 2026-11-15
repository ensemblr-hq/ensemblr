//! Fixtures with several Environments, for the tests and the scenes: no
//! daemons, each Environment's summaries folded as its feed would.

use ensemblr_client::{Older, WorkspacesEvent};
use ensemblr_core::EnvironmentId;

use super::{AppState, Feed};
use crate::model::Connection;
use crate::model::environment::Reach;
use crate::model::workspaces::Everything;
use crate::state::environments::{EnvironmentConn, Slot};

impl AppState {
    /// The own Environment given an id, as its daemon says it once it
    /// answers; its summaries stay what they were.
    pub(crate) fn with_own_environment(mut self, id: EnvironmentId) -> Self {
        self.environments.own.id = Some(id);
        self.environments.own.name = Some("This Mac".to_owned());
        self.rekey();
        self
    }

    /// A saved Environment `id`, called `name`, connected and holding
    /// `everything`.
    pub(crate) fn with_ready_environment(
        mut self,
        id: EnvironmentId,
        name: &str,
        everything: Everything,
    ) -> Self {
        let slot = self.push_environment(id, name);
        self.fold_slot(
            slot,
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: everything.projects,
                workspaces: everything.workspaces,
                sessions: everything.sessions,
                harnesses: everything.harnesses,
            }),
        );
        self
    }

    /// A saved Environment that isn't Ready: `connection` says how, `older`
    /// which side needs the update, `details` what went wrong.
    pub(crate) fn with_environment_down(
        mut self,
        id: EnvironmentId,
        name: &str,
        connection: Connection,
        older: Option<Older>,
        details: Vec<String>,
    ) -> Self {
        let slot = self.push_environment(id, name);
        if let Some(conn) = self.environments.slot_mut(slot) {
            conn.connection = connection;
            conn.older = older;
            conn.down_log = details;
        }
        self
    }

    /// A switch of `workspace` under way, as the composer shows it.
    pub(crate) fn set_switching(
        &mut self,
        workspace: ensemblr_core::WorkspaceId,
        switching: crate::model::environment_picker::Switching,
    ) {
        self.switching.insert(workspace, switching);
    }

    /// Folds `feed` into `slot`'s connection: what its pump does.
    #[cfg(test)]
    pub(crate) fn fold_into(&mut self, slot: Slot, feed: Feed) {
        self.fold_slot(slot, feed);
    }

    fn push_environment(&mut self, id: EnvironmentId, name: &str) -> Slot {
        self.environments.others.push(EnvironmentConn::saved(
            id,
            name.to_owned(),
            Reach::default(),
        ));
        Slot::Other(self.environments.others.len() - 1)
    }

    /// Takes `selected` and the cursor to the own Environment's new key.
    fn rekey(&mut self) {
        let own = self.environments.own_key();
        if let Some(key) = self.selected.as_mut() {
            key.env = own;
        }
        if let Some(key) = self.cursor.as_mut() {
            key.env = own;
        }
    }
}
