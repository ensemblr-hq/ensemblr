//! A daemon with one Project and one ready Workspace, in a temporary
//! directory, for the control layer's handler and dispatch tests; Sessions
//! are recorded straight into the log, with no Harness behind them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_control::{Origin, OriginKind};
use ensemblr_core::bundle::GitOid;
use ensemblr_core::control::Lineage;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::paths::Places;
use ensemblr_core::worktree::{WorktreeEvent, WorktreeName};
use ensemblr_core::{BranchName, HarnessId, PermissionMode, SessionId, WorkspaceId, WorktreeId};
use ensemblr_policy::Spelling;
use ensemblr_protocol::{
    NewWorkspace, Request, RequestId, Response, ServerFrame, SourceRequest, Update,
};
use tempfile::TempDir;
use tokio::sync::mpsc;

use crate::config::Config;
use crate::outbox::{ConnectionId, Outbox, Subscriber};
use crate::shared::Shared;
use crate::{ops, spawn};

const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "Test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

/// Opens a daemon with no Harness and no file watching, its places under
/// `top`, so opening `top` again restarts it.
///
/// # Arguments
///
/// * `top` - the folder the daemon's places go under.
///
/// # Returns
///
/// The daemon's state.
///
/// # Panics
///
/// When the daemon can't be opened.
pub(crate) fn open_harnessless(top: &Path) -> Arc<Shared> {
    Shared::open(Config {
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    })
    .unwrap()
}

/// The daemon and its one Workspace.
pub(crate) struct Fixture {
    pub(crate) temp: TempDir,
    pub(crate) shared: Arc<Shared>,
    pub(crate) workspace: WorkspaceId,
    pub(crate) worktree: PathBuf,
}

fn config(top: &Path) -> Config {
    Config {
        gh: top.join("no-gh"),
        git_env: GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    }
}

impl Fixture {
    /// A repository with one commit, added as a Project, and a Workspace
    /// cut from it.
    pub(crate) async fn new() -> Self {
        Self::with_config(|_| {}).await
    }

    /// The same, the daemon's config first changed by `change` (phase 14:
    /// Linear at the fake).
    pub(crate) async fn with_config(change: impl FnOnce(&mut Config)) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let top = temp.path();
        let repo = top.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(repo.join("README.md"), "# repo\n").unwrap();
        let mut config = config(top);
        change(&mut config);
        let status = spawn::script(
            &config,
            "git init --quiet --initial-branch main && git add . && git commit --quiet --message first",
        )
        .current_dir(&repo)
        .envs(config.git_env.iter().map(|(name, value)| (name, value)))
        .status()
        .await
        .unwrap();
        assert!(status.success());
        let shared = Shared::open(config).unwrap();
        let Ok(Response::Project { project }) =
            ops::handle(&shared, Request::AddProject { path: repo }).await
        else {
            panic!("no Project");
        };
        let created = ops::handle(
            &shared,
            Request::CreateWorkspace(NewWorkspace {
                id: None,
                project: project.id,
                source: SourceRequest::DefaultBranch,
                base: None,
                name: Some("control-tests".to_owned()),
                prompt: None,
            }),
        )
        .await;
        let Ok(Response::Workspace { summary, .. }) = created else {
            panic!("{created:?}");
        };
        let workspace = summary.id;
        let deadline = Instant::now() + Duration::from_secs(10);
        while crate::workspaces::live_worktree(&shared, workspace).is_err()
            && Instant::now() < deadline
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let worktree = crate::workspaces::live_worktree(&shared, workspace).unwrap();
        Self {
            temp,
            shared,
            workspace,
            worktree,
        }
    }

    /// Records a Session of the Workspace with `lineage` and `modes`.
    pub(crate) fn session(&self, lineage: Lineage, modes: SessionModes) -> SessionId {
        self.session_in(lineage, modes, None)
    }

    /// Records a live Child worktree `name` of the Workspace, in the log
    /// only: there is no folder or branch behind it (ADR 0205).
    pub(crate) fn child(&self, name: &str) -> WorktreeId {
        let worktree = WorktreeId::from_uuid(uuid::Uuid::now_v7());
        let event = WorkspaceEvent::Worktree(WorktreeEvent::Cut {
            worktree,
            name: WorktreeName::new(name).unwrap(),
            slug: name.to_owned(),
            branch: BranchName::new(format!("control-tests--{name}")).unwrap(),
            fork: GitOid::parse(&"a".repeat(40)).unwrap(),
            cut_by: None,
        });
        crate::workspaces::record(&self.shared, self.workspace, &event, |_| Ok(())).unwrap();
        worktree
    }

    /// [`Fixture::session`] in the Child worktree `worktree`.
    pub(crate) fn session_in(
        &self,
        lineage: Lineage,
        modes: SessionModes,
        worktree: Option<WorktreeId>,
    ) -> SessionId {
        let session = SessionId::from_uuid(uuid::Uuid::now_v7());
        crate::workspaces::record(
            &self.shared,
            self.workspace,
            &WorkspaceEvent::SessionOpened {
                session,
                harness: HarnessId::Fake,
                model: None,
                thinking: None,
                harness_session: None,
                branch_of: None,
                modes,
                lineage,
                worktree,
            },
            |_| Ok(()),
        )
        .unwrap();
        session
    }

    /// The origin of `session`'s Harness.
    pub(crate) fn origin(&self, session: SessionId, lineage: Lineage) -> Origin {
        Origin {
            kind: OriginKind::Session {
                session,
                harness: HarnessId::Fake,
            },
            workspace: Some(self.workspace),
            lineage,
            has_chat_tab: true,
            spelling: Spelling::Mcp,
        }
    }

    /// A root Session and its origin, with `modes`.
    pub(crate) fn root(&self, modes: SessionModes) -> Origin {
        let session = self.session(Lineage::ROOT, modes);
        self.origin(session, Lineage::ROOT)
    }

    /// The Workspace's terminal origin.
    pub(crate) fn terminal(&self) -> Origin {
        Origin {
            kind: OriginKind::Terminal {
                tree: format!("ws:{}:run", self.workspace),
            },
            workspace: Some(self.workspace),
            lineage: Lineage::ROOT,
            has_chat_tab: false,
            spelling: Spelling::Bare,
        }
    }

    /// Sets the Workspace's Permission mode.
    pub(crate) fn mode(&self, mode: PermissionMode) {
        crate::workspaces::record(
            &self.shared,
            self.workspace,
            &WorkspaceEvent::PermissionModeChanged { mode: Some(mode) },
            |_| Ok(()),
        )
        .unwrap();
    }

    /// An app following the control subscription: what it receives.
    pub(crate) fn app(&self) -> mpsc::Receiver<ServerFrame> {
        let (frames, received) = mpsc::channel(256);
        let outbox = Outbox::new(ConnectionId(9), frames);
        let _subscribed = crate::control::feed::subscribe(
            &self.shared,
            Subscriber::new(RequestId(1), outbox),
            true,
        );
        received
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.shared.close();
    }
}

/// The control updates `received` holds now.
pub(crate) fn updates(
    received: &mut mpsc::Receiver<ServerFrame>,
) -> Vec<ensemblr_protocol::ControlUpdate> {
    let mut found = Vec::new();
    while let Ok(frame) = received.try_recv() {
        if let ServerFrame::Update {
            update: Update::Control(update),
            ..
        } = frame
        {
            found.push(update);
        }
    }
    found
}
