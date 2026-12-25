//! A daemon's state with one live Workspace in it, for the source's unit
//! tests: the records are put in directly, the Project's checkout is a real
//! repository with an `origin`, and nothing touches the network or the
//! user's git configuration.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use ensemblr_core::layers::PersonalSettings;
use ensemblr_core::paths::Places;
use ensemblr_core::session::HarnessId;
use ensemblr_core::session::SessionRecord;
use ensemblr_core::settings::Parsed;
use ensemblr_core::{
    BoardColumn, BranchName, Lifecycle, NameState, Ownership, Project, ProjectId, ProjectName,
    SessionId, Source, Workspace, WorkspaceId, WorkspaceName,
};
use ensemblr_protocol::{SetupState, WorkState};
use tempfile::TempDir;

use crate::config::Config;
use crate::shared::Shared;
use crate::state::{ProjectEntry, WorkspaceEntry};
use crate::store::{ProjectPlace, WorkspacePlace};

/// The git environment tests run with.
pub(in crate::moves) const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "Test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

/// `git <args>` in `dir`: its output, trimmed.
pub(in crate::moves) fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir)
        .args(args)
        .envs(GIT_ENV)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// A state with a Project and a live Workspace.
pub(in crate::moves) struct Fixture {
    pub(in crate::moves) shared: Arc<Shared>,
    pub(in crate::moves) project: ProjectId,
    pub(in crate::moves) workspace: WorkspaceId,
    pub(in crate::moves) session: SessionId,
    /// The Project's checkout.
    pub(in crate::moves) root: PathBuf,
    /// The Workspace's worktree.
    pub(in crate::moves) worktree: PathBuf,
    pub(in crate::moves) dir: TempDir,
}

impl Fixture {
    /// A Project whose checkout has an `origin`, and a Workspace whose
    /// worktree is a plain folder with a `.context/`. Call it inside a
    /// tokio runtime.
    pub(in crate::moves) fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let config = Config {
            git_env: GIT_ENV
                .iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect(),
            harnesses: false,
            ..Config::new(Places::under(&dir.path().join("dirs"))).without_file_watching()
        };
        let mut config = config;
        config.harness_homes = crate::config::Homes {
            home: dir.path().join("home"),
            codex: dir.path().join("codex"),
            pi: dir.path().join("pi"),
        };
        let shared = Shared::open(config).unwrap();
        let root = dir.path().join("repo");
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "--quiet", "--initial-branch", "main"]);
        git(
            &root,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/acme/demo.git",
            ],
        );
        let worktree = dir.path().join("worktree");
        std::fs::create_dir_all(worktree.join(".context")).unwrap();
        let (project, workspace, session) = (
            ProjectId::from_uuid(uuid::Uuid::from_u128(1)),
            WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
            SessionId::from_uuid(uuid::Uuid::from_u128(3)),
        );
        let mut sessions = BTreeMap::new();
        sessions.insert(session, SessionRecord::opened(HarnessId::Fake, None));
        let mut records = shared.state.records_mut();
        records.projects.insert(
            project,
            ProjectEntry {
                project: Project {
                    id: project,
                    name: ProjectName::new("demo").unwrap(),
                    remote: Some("acme/demo".to_owned()),
                },
                place: ProjectPlace {
                    path: root.clone(),
                    slug: "demo".to_owned(),
                    cloned: false,
                },
                personal: PersonalSettings::default(),
            },
        );
        records.workspaces.insert(
            workspace,
            WorkspaceEntry {
                workspace: Workspace {
                    id: workspace,
                    project,
                    name: WorkspaceName::new("dune").unwrap(),
                    naming: NameState::default(),
                    branch: BranchName::new("dune").unwrap(),
                    ownership: Ownership::Cut,
                    base: None,
                    source: Source::DefaultBranch,
                    column: BoardColumn::default(),
                    rank: String::new(),
                    pinned: false,
                    locked: false,
                    lifecycle: Lifecycle::Live,
                    sessions,
                    permission_mode: None,
                    moved_to: None,
                    children: BTreeMap::new(),
                },
                place: WorkspacePlace {
                    path: worktree.clone(),
                    slug: "dune".to_owned(),
                    port: 3000,
                },
                work: WorkState::Ready,
                setup: SetupState::NotRun,
                settings: Parsed::default(),
                mark: None,
                archive: None,
            },
        );
        drop(records);
        Self {
            shared,
            project,
            workspace,
            session,
            root,
            worktree,
            dir,
        }
    }

    /// As [`Fixture::new`], but the Workspace's worktree is a real one: its
    /// branch `dune` is checked out in it, with a commit behind it.
    pub(in crate::moves) fn real() -> Self {
        let fixture = Self::new();
        std::fs::remove_dir_all(&fixture.worktree).unwrap();
        std::fs::write(fixture.root.join("README.md"), "demo\n").unwrap();
        git(&fixture.root, &["add", "."]);
        git(&fixture.root, &["commit", "--quiet", "--message", "first"]);
        git(
            &fixture.root,
            &[
                "worktree",
                "add",
                "--quiet",
                "-b",
                "dune",
                fixture.worktree.to_str().unwrap(),
            ],
        );
        std::fs::create_dir_all(fixture.worktree.join(".context/plans")).unwrap();
        std::fs::write(fixture.worktree.join(".context/plans/p.md"), "plan\n").unwrap();
        fixture
    }

    /// What the Workspace is doing, as the records have it.
    pub(in crate::moves) fn work(&self) -> WorkState {
        self.shared
            .state
            .records()
            .workspaces
            .get(&self.workspace)
            .unwrap()
            .work
    }
}
