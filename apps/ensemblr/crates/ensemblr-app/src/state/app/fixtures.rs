//! Fixtures with several Environments, for the tests and the scenes: no
//! daemons, each Environment's summaries folded as its feed would.

use std::path::PathBuf;

use ensemblr_client::{Older, WorkspaceDetail, WorkspacesEvent};
use ensemblr_core::{EnvironmentId, WorkspaceId};
use gpui::{AppContext as _, Context};

use super::{AppState, Feed};
use crate::model::Connection;
use crate::model::environment::Reach;
use crate::model::workspaces::Everything;
use crate::state::environments::{EnvironmentConn, Slot};
use crate::state::workspace::WorkspaceModel;

impl AppState {
    /// Puts the worktree of `workspace`, which the state holds, at `folder`,
    /// as its detail says once the daemon answers. `cx` makes its model.
    pub(crate) fn place_worktree(
        &mut self,
        workspace: WorkspaceId,
        folder: PathBuf,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(summary) = self.store().workspace(workspace).cloned() else {
            return;
        };
        let detail = WorkspaceDetail {
            summary,
            path: folder,
            port: 0,
            source: ensemblr_core::Source::DefaultBranch,
            settings: ensemblr_core::settings::RepoSettings::default(),
            settings_diagnostics: Vec::new(),
            files: Vec::new(),
            watch: ensemblr_client::WatchState::default(),
            dock: ensemblr_client::Dock::default(),
        };
        let key = self.key(workspace);
        self.models
            .insert(key, cx.new(|_| WorkspaceModel::holding(detail)));
    }

    /// The own Environment given an id, as its daemon says it once it
    /// answers; its summaries stay what they were.
    pub(crate) fn with_own_environment(mut self, id: EnvironmentId) -> Self {
        self.environments.own.id = Some(id);
        self.environments.own.name = Some("This Mac".to_owned());
        self.rekey();
        self
    }

    /// Two Environments that both clone `github.com/o/r`, one Workspace each,
    /// and a Project and Workspace only the second has. Its limits are the tests'.
    ///
    /// Returns this computer (Environment 1, Project 1, Workspace 1) with
    /// `Studio` (Environment 2, Projects 101 and 102) connected.
    #[cfg(test)]
    pub(crate) fn two_environments() -> Self {
        use crate::model::workspaces::testing::{project, workspace};

        let env = |n| EnvironmentId::from_uuid(uuid::Uuid::from_u128(n));
        let origin = Some("github.com/o/r".to_owned());
        let (mut mine, mut theirs) = (project(1, "r"), project(101, "r"));
        mine.origin.clone_from(&origin);
        theirs.origin = origin;
        mine.origin_url = Some("git@github.com:o/r.git".to_owned());
        theirs.origin_url.clone_from(&mine.origin_url);
        let mut app = Self::offline().patient();
        app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![mine],
            workspaces: vec![workspace(1, 1, "mine")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }));
        app.with_own_environment(env(1)).with_ready_environment(
            env(2),
            "Studio",
            Everything {
                projects: vec![theirs, project(102, "only there")],
                workspaces: vec![workspace(101, 101, "theirs"), workspace(102, 102, "alone")],
                ..Everything::default()
            },
        )
    }

    /// The state with each of its limits at the tests' patience, which only
    /// guards against a hang.
    #[cfg(test)]
    pub(crate) const fn patient(mut self) -> Self {
        self.limits.issue_takers = crate::state::fake_daemon::PATIENCE;
        self
    }

    /// The state running on `io`, so its requests have a runtime to go
    /// through.
    #[cfg(test)]
    pub(crate) fn with_io(mut self, io: &crate::runtime::Io) -> Self {
        self.io = Some(io.clone());
        self
    }

    /// Whether the app would make `workspace` again from the request that
    /// made it.
    #[cfg(test)]
    pub(crate) fn remembers_source(&self, workspace: WorkspaceId) -> bool {
        self.sources.contains_key(&workspace)
    }

    /// Environment `env`, connected through `client`, as its pump would
    /// say once the daemon answers.
    #[cfg(test)]
    pub(crate) fn with_environment_client(
        mut self,
        env: EnvironmentId,
        client: ensemblr_client::Client,
    ) -> Self {
        self.set_environment_client(env, client);
        self
    }

    /// Makes `client` what Environment `env` is reached through, as a
    /// connection made again does.
    #[cfg(test)]
    pub(crate) fn set_environment_client(
        &mut self,
        env: EnvironmentId,
        client: ensemblr_client::Client,
    ) {
        if let Some(slot) = self.environments.slot_of(env)
            && let Some(conn) = self.environments.slot_mut(slot)
        {
            conn.client = Some(client);
        }
    }

    /// Takes this Machine's own client away, as before its daemon first
    /// answers.
    #[cfg(test)]
    pub(crate) fn drop_own_client(&mut self) {
        self.environments.own.client = None;
    }

    /// Puts this Machine's own connection at `connection`.
    #[cfg(test)]
    pub(crate) fn set_own_connection(&mut self, connection: Connection) {
        self.environments.own.connection = connection;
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
        workspace: WorkspaceId,
        switching: crate::model::environment_picker::Switching,
    ) {
        self.switching.insert(workspace, switching);
    }

    /// Folds `feed` into `slot`'s connection: what its pump does.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn fold_into(&mut self, slot: Slot, feed: Feed) {
        self.fold_slot(slot, feed);
    }

    /// Adds the saved Environment `id`, named `name`, reached over ssh as a
    /// Machine of that name, and returns its slot.
    fn push_environment(&mut self, id: EnvironmentId, name: &str) -> Slot {
        self.environments.others.push(EnvironmentConn::saved(
            id,
            name.to_owned(),
            Reach::Ssh(
                ensemblr_client::SshTarget {
                    host: name.to_lowercase(),
                    user: None,
                    port: None,
                    identity: None,
                },
                None,
            ),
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
