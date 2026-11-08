//! Two Ensemblr Machines and a Sync server in one temporary directory: A
//! opens the fixture's Project, B has its own clone of the same origin,
//! both daemons play the fake Harness and keep its journal, and both sign
//! in to one Account on an `ensemblr_server::testing` server. Nothing
//! touches the user's places or a real server (ADR 0106).
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::PathBuf;
use std::time::Duration;

use ensemblr_client::{
    Client, LeaseView, NewWorkspace, SourceRequest, SyncOverview, WorkspaceSyncView,
};
use ensemblr_core::paths::Places;
use ensemblr_core::{EmailAddress, ProjectId, WorkspaceId};
use ensemblr_daemon::{Config, Daemon};
use ensemblr_fake_harness::{FakeConfig, FakeJournal};
use ensemblr_server::testing::TestServer;

use crate::support::sessions::{PATIENCE, fake};
use crate::support::{Fixture, git, path};

/// The Account both Machines sign in to.
pub(crate) const EMAIL: &str = "ada@example.com";

/// One Machine: a daemon on the fake, its client and its journal.
pub(crate) struct Machine {
    pub(crate) daemon: Option<Daemon>,
    pub(crate) client: Client,
    pub(crate) journal: FakeJournal,
    pub(crate) config: Config,
}

impl Machine {
    /// A daemon on `config`, the fake writing to a fresh journal.
    pub(crate) async fn start(config: Config, rate: f64) -> Self {
        let journal = FakeJournal::default();
        let fake = FakeConfig {
            journal: Some(journal.clone()),
            exec_bash: true,
            ..fake(rate)
        };
        let config = Config {
            fake: Some(fake),
            ..config
        };
        let daemon = Daemon::start(config.clone()).await.unwrap();
        let client = Client::connect(daemon.socket(), "sync test").await.unwrap();
        Self {
            daemon: Some(daemon),
            client,
            journal,
            config,
        }
    }

    /// Stops the daemon, as a closed laptop would: its lease stays held.
    pub(crate) async fn stop(&mut self) {
        if let Some(daemon) = self.daemon.take() {
            daemon.shutdown().await;
        }
    }

    /// Starts the daemon again on the same places.
    pub(crate) async fn restart(&mut self) {
        self.stop().await;
        let daemon = Daemon::start(self.config.clone()).await.unwrap();
        self.client = Client::connect(daemon.socket(), "sync test").await.unwrap();
        self.daemon = Some(daemon);
    }

    /// Signs in to `server`'s Account at [`EMAIL`], with `recovery_key`
    /// for an Account that exists: the new Account's key, if it made one.
    pub(crate) async fn sign_in(
        &self,
        server: &TestServer,
        recovery_key: Option<String>,
    ) -> Option<String> {
        let address = format!("http://{}", server.address());
        let email = EmailAddress::parse(EMAIL).unwrap();
        self.client
            .request_sign_in_code(address.clone(), email.clone())
            .await
            .unwrap();
        let code = server.code_for(EMAIL);
        self.client
            .sign_in(address, email, code, recovery_key)
            .await
            .unwrap()
            .recovery_key
    }

    /// Waits until `check` holds for the sync overview, running a round
    /// each time.
    pub(crate) async fn until<T>(&self, check: impl Fn(&SyncOverview) -> Option<T>) -> T {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            let overview = self.client.sync_overview(true).await.unwrap();
            if let Some(found) = check(&overview) {
                return found;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "waited too long: {overview:?}"
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Waits until `workspace`'s lease is as `wanted` says.
    pub(crate) async fn lease_until(
        &self,
        workspace: WorkspaceId,
        wanted: impl Fn(&LeaseView) -> bool,
    ) -> WorkspaceSyncView {
        self.until(|overview| {
            overview
                .workspaces
                .iter()
                .find(|view| view.workspace == workspace && wanted(&view.lease))
                .cloned()
        })
        .await
    }
}

/// The server, A on the fixture's Project with a Workspace, and B with its
/// own clone of the same origin, both signed in.
pub(crate) struct Pair {
    pub(crate) fixture: Fixture,
    pub(crate) a: Machine,
    pub(crate) b: Machine,
    pub(crate) project: ProjectId,
    pub(crate) workspace: WorkspaceId,
    /// B's clone of the Project.
    pub(crate) b_root: PathBuf,
}

impl Pair {
    /// Starts both Machines against `server`.
    pub(crate) async fn start(server: &TestServer) -> Self {
        let fixture = Fixture::new();
        on_github(&fixture, &fixture.root);
        let a = Machine::start(fixture.config(), 50.0).await;
        let project = a.client.add_project(&fixture.root).await.unwrap().id;
        let workspace = a
            .client
            .create_workspace(NewWorkspace {
                id: None,
                project,
                source: SourceRequest::DefaultBranch,
                base: None,
                name: None,
                prompt: None,
            })
            .await
            .unwrap()
            .summary
            .id;
        let b_root = fixture.temp.path().join("b/src/demo");
        std::fs::create_dir_all(b_root.parent().unwrap()).unwrap();
        clone_on_github(&fixture, &b_root);
        let b_places = Places::under(&fixture.temp.path().join("b/dirs"));
        let b = Machine::start(
            Config {
                places: b_places,
                ..fixture.config()
            },
            50.0,
        )
        .await;
        let recovery_key = a.sign_in(server, None).await;
        assert!(
            recovery_key.is_some(),
            "a new Account shows its Recovery key once"
        );
        assert_eq!(b.sign_in(server, recovery_key).await, None);
        Self {
            fixture,
            a,
            b,
            project,
            workspace,
            b_root,
        }
    }

    /// B maps the Project to its clone, once it has learnt of it.
    pub(crate) async fn map_on_b(&self) {
        let workspace = self.workspace;
        self.b
            .until(|overview| {
                overview
                    .workspaces
                    .iter()
                    .any(|view| view.workspace == workspace)
                    .then_some(())
            })
            .await;
        self.b
            .client
            .map_project(self.project, self.b_root.clone())
            .await
            .unwrap();
    }

    /// A's or B's worktree of the Workspace: the one on its Owned branch
    /// under `places`.
    pub(crate) async fn worktree(&self, machine: &Machine) -> PathBuf {
        let summaries = machine
            .client
            .list_workspaces(Some(self.project), false)
            .await
            .unwrap();
        let summary = summaries
            .iter()
            .find(|summary| summary.id == self.workspace)
            .unwrap();
        worktree_under(&machine.config.places, summary.branch.as_str())
    }
}

/// The GitHub repository every clone's `origin` names, which git reads as
/// the fixture's bare origin: a Project moves by its GitHub remote.
const REMOTE_URL: &str = "https://github.com/octocat/demo.git";

/// Points `clone`'s `origin` at [`REMOTE_URL`], which stands for the
/// fixture's origin there.
pub(crate) fn on_github(fixture: &Fixture, clone: &std::path::Path) {
    git(clone, &["remote", "set-url", "origin", REMOTE_URL]);
    let instead = format!("url.{}.insteadOf", path(&fixture.origin));
    git(clone, &["config", &instead, REMOTE_URL]);
}

/// A clone of the fixture's origin at `to`, its `origin` on GitHub.
pub(crate) fn clone_on_github(fixture: &Fixture, to: &std::path::Path) {
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    git(
        fixture.temp.path(),
        &["clone", "--quiet", path(&fixture.origin), path(to)],
    );
    on_github(fixture, to);
}

/// The worktree on `branch` under `places`' workspaces.
fn worktree_under(places: &Places, branch: &str) -> PathBuf {
    let projects = std::fs::read_dir(places.workspaces()).unwrap();
    projects
        .flat_map(|project| std::fs::read_dir(project.unwrap().path()).unwrap())
        .map(|entry| entry.unwrap().path())
        .find(|path: &PathBuf| {
            path.join(".git").exists()
                && crate::support::git_out(path, &["rev-parse", "--abbrev-ref", "HEAD"]) == branch
        })
        .expect("the Workspace's worktree")
}

/// A runtime for the daemons, apart from the server's own.
pub(crate) fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
}
