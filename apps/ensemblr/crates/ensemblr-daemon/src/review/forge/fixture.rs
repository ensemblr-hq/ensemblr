//! A daemon's state in a temporary directory for review's in-crate tests:
//! an origin with `main`, a root clone on `work`, a Workspace cut for
//! GitHub issue 5, phase 4's fake `gh` first on its `PATH` with phase 10's
//! pull request fake behind it (`tests/it/support/review-gh`), and pull
//! request 7 open on the Workspace's branch.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting};
use ensemblr_core::paths::Places;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::pr::{
    Check, CheckState, MergeStateStatus, Mergeable, PrRef, PrSnapshot, PrState,
};
use ensemblr_core::{BranchName, ProjectId, WorkspaceId};
use ensemblr_protocol::{NewWorkspace, Request, Response, SourceRequest};
use gix::ObjectId;
use tempfile::TempDir;

use super::monitor::{Scope, Watched};
use crate::config::Config;
use crate::forge::Remote;
pub(in crate::review) use crate::git::read::tests::git;
use crate::git::remote::RemoteKey;
use crate::ops;
use crate::shared::Shared;

const FAKE_GH: &str = include_str!("../../../tests/it/support/fake-gh");
const REVIEW_GH: &str = include_str!("../../../tests/it/support/review-gh");

/// The pull request the fixture opens.
pub(in crate::review) const NUMBER: u64 = 7;

/// Gives `root` a classified GitHub origin fetched through local `origin`.
fn github_origin(root: &Path, origin: &Path) {
    git(
        root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/octocat/demo.git",
        ],
    );
    git(
        root,
        &[
            "config",
            &format!("url.{}.insteadOf", origin.display()),
            "https://github.com/octocat/demo.git",
        ],
    );
}

/// Where a Workspace on `octocat/x` whose remote names `forge` looks for its
/// pull request.
pub(super) fn scope(project: ProjectId, forge: Option<ForgeRepo>) -> Scope {
    Scope {
        project,
        branch: BranchName::new("octocat/x").unwrap(),
        remote: Ok(Remote {
            name: "origin".to_owned(),
            urls: Vec::new(),
            key: RemoteKey::default(),
            forge,
        }),
        tip: Some(ObjectId::null(gix::hash::Kind::Sha1)),
        archived: false,
    }
}

/// A Workspace watched with pull request 7 of `octocat/demo` in `state`, whose
/// one check is `check`, while its remote names `forge`.
pub(super) fn watched(state: PrState, check: CheckState, forge: Option<ForgeRepo>) -> Watched {
    let project = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5e00".parse().unwrap();
    let mut watched = Watched {
        scope: Some(scope(project, forge)),
        ..Watched::default()
    };
    watched.stored.snapshot = Some(PrSnapshot {
        pr: PrRef {
            number: NUMBER,
            url: "https://github.com/octocat/demo/pull/7".to_owned(),
            head: BranchName::new("octocat/x").unwrap(),
            base: BranchName::new("main").unwrap(),
        },
        state,
        title: "x".to_owned(),
        body: String::new(),
        head: CommitId::from_bytes([1; 20]),
        base_commit: None,
        mergeable: Mergeable::Mergeable,
        merge_state: MergeStateStatus::Clean,
        review_decision: None,
        checks: vec![Check {
            name: "test".to_owned(),
            state: check,
            required: None,
            link: None,
            workflow: None,
        }],
        comments: 0,
        updated_at: 0,
        merge_detail: None,
        approvals: None,
    });
    watched
}

/// `octocat/demo` on github.com.
pub(super) fn demo() -> ForgeRepo {
    ForgeRepo::new(Forge::Github, "github.com", "octocat/demo")
}

/// One test's world.
#[derive(Debug)]
pub(in crate::review) struct World {
    /// Everything is under it.
    pub(in crate::review) temp: TempDir,
    /// The daemon's state.
    pub(in crate::review) shared: Arc<Shared>,
    /// The Workspace.
    pub(in crate::review) workspace: WorkspaceId,
    /// Its worktree.
    pub(in crate::review) worktree: PathBuf,
    /// Its branch.
    pub(in crate::review) branch: String,
    /// The fake `gh`'s state.
    pub(in crate::review) gh: PathBuf,
    /// A clone that pushes to origin, standing for GitHub's merges.
    pub(in crate::review) seed: PathBuf,
}

/// The world's config under `top`, watching files if `watch_files`.
fn config(top: &Path, watch_files: bool) -> Config {
    let bin = top.join("bin");
    let mut path = OsString::from(bin.as_os_str());
    if let Some(inherited) = std::env::var_os("PATH") {
        path.push(":");
        path.push(inherited);
    }
    Config {
        path,
        gh: bin.join("gh"),
        git_env: crate::GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        watch_files,
        ..Config::new(Places::under(&top.join("dirs")))
    }
}

/// Opens a daemon's state on `config` with the monitor's timers stopped before
/// they first run. A test that takes over a second, as on a busy machine, would
/// otherwise have the repository probed beside what it does itself. One that
/// wants the timers starts them.
fn open(config: Config) -> Arc<Shared> {
    let shared = Shared::open(config).unwrap();
    super::stopping(&shared);
    shared
}

/// Writes the program `text` at `path`.
pub(in crate::review) fn executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

impl World {
    /// The world, with pull request 7 open and its one check passing.
    pub(in crate::review) async fn new() -> Self {
        Self::build(false).await
    }

    /// The same, with a daemon that hears its files change.
    pub(in crate::review) async fn watching() -> Self {
        Self::build(true).await
    }

    /// Builds the world, watching files if `watch_files`.
    async fn build(watch_files: bool) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let top = temp.path().to_owned();
        let gh = top.join("gh");
        let (origin, seed, root) = (
            gh.join("remotes/demo.git"),
            top.join("seed"),
            top.join("src/demo"),
        );
        fs::create_dir_all(top.join("bin")).unwrap();
        fs::create_dir_all(&origin).unwrap();
        executable(&top.join("bin/gh"), FAKE_GH);
        executable(&gh.join("more"), REVIEW_GH);
        fs::write(gh.join("login"), "octocat\n").unwrap();
        fs::write(
            gh.join("issue-5.json"),
            r#"{"number":5,"title":"Fix the login","url":"https://github.com/octocat/demo/issues/5","state":"OPEN"}"#,
        )
        .unwrap();
        git(
            &origin,
            &["init", "--quiet", "--bare", "--initial-branch", "main"],
        );
        git(
            &top,
            &[
                "clone",
                "--quiet",
                origin.to_str().unwrap(),
                seed.to_str().unwrap(),
            ],
        );
        git(&seed, &["checkout", "--quiet", "-b", "main"]);
        fs::write(seed.join("README.md"), "demo\n").unwrap();
        git(&seed, &["add", "."]);
        git(&seed, &["commit", "--quiet", "--message", "first"]);
        git(&seed, &["push", "--quiet", "origin", "main"]);
        fs::create_dir_all(root.parent().unwrap()).unwrap();
        git(
            &top,
            &[
                "clone",
                "--quiet",
                origin.to_str().unwrap(),
                root.to_str().unwrap(),
            ],
        );
        github_origin(&root, &origin);
        git(&root, &["checkout", "--quiet", "-b", "work"]);

        let shared = open(config(&top, watch_files));
        let Ok(Response::Project { project }) =
            ops::handle(&shared, Request::AddProject { path: root.clone() }).await
        else {
            panic!("no Project");
        };
        let created = ops::handle(
            &shared,
            Request::CreateWorkspace(NewWorkspace {
                id: None,
                project: project.id,
                source: SourceRequest::Issue {
                    repo: None,
                    number: 5,
                    assigned_ok: false,
                    id: None,
                },
                base: None,
                name: None,
                prompt: None,
            }),
        )
        .await;
        let Ok(Response::Workspace { summary, .. }) = created else {
            panic!("{created:?}");
        };
        let worktree = shared.state.records().workspaces[&summary.id]
            .place
            .path
            .clone();
        let world = Self {
            temp,
            shared,
            workspace: summary.id,
            worktree,
            branch: summary.branch.as_str().to_owned(),
            gh,
            seed,
        };
        world.name_repository("octocat/demo");
        world.pull_request(NUMBER, "OPEN");
        world.write(
            "checks-7.json",
            r#"[{"name":"test","bucket":"pass","state":"SUCCESS","link":"https://ci/1"}]"#,
        );
        world
    }

    /// Writes `name` in the fake's state.
    pub(in crate::review) fn write(&self, name: &str, text: &str) {
        let path = self.gh.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Pull request `number` on the Workspace's branch, `state`, at its
    /// head, and the merged one `pr merge` puts in its place.
    pub(in crate::review) fn pull_request(&self, number: u64, state: &str) {
        let head = git(&self.worktree, &["rev-parse", "HEAD"]);
        let json = |state: &str, merged_at: &str| {
            format!(
                r#"{{"number":{number},"url":"https://github.com/octocat/demo/pull/{number}","state":"{state}","isDraft":false,"title":"Fix the login","body":"","headRefName":"{branch}","headRefOid":"{head}","baseRefName":"main","mergeable":"MERGEABLE","mergeStateStatus":"CLEAN","reviewDecision":"","comments":[],"reviews":[],"updatedAt":"2026-10-20T09:13:01Z","mergedAt":{merged_at}}}"#,
                branch = self.branch,
            )
        };
        self.write(&format!("branch-{number}"), &self.branch);
        self.write(&format!("pr-{}.json", self.branch), &json(state, "null"));
        self.write(
            &format!("pr-{}.merged.json", self.branch),
            &json("MERGED", r#""2026-10-21T08:00:00Z""#),
        );
    }

    /// The Project's checkout.
    /// Makes `body` the description of the pull request on the branch, open
    /// and merged.
    pub(in crate::review) fn describe(&self, body: &str) {
        for name in [
            format!("pr-{}.json", self.branch),
            format!("pr-{}.merged.json", self.branch),
        ] {
            let path = self.gh.join(&name);
            let mut pr: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            pr["body"] = body.into();
            self.write(&name, &pr.to_string());
        }
    }

    pub(in crate::review) fn root(&self) -> PathBuf {
        fs::canonicalize(self.temp.path().join("src/demo")).unwrap()
    }

    /// Points the Project's `origin` at `url`.
    pub(in crate::review) fn set_origin(&self, url: &str) {
        git(&self.root(), &["remote", "set-url", "origin", url]);
    }

    /// Sets the Workspace's committed `git.forge` to `setting`.
    pub(in crate::review) fn set_forge(&self, setting: Option<ForgeSetting>) {
        let mut records = self.shared.state.records_mut();
        let entry = records.workspaces.get_mut(&self.workspace).unwrap();
        entry.settings.settings.git.forge = setting;
    }

    /// Has the fake `gh` say the repository is `path` on github.com.
    pub(in crate::review) fn name_repository(&self, path: &str) {
        let answer = format!(
            r#"{{"nameWithOwner":"{path}","url":"https://github.com/{path}","squashMergeAllowed":true,"mergeCommitAllowed":true,"rebaseMergeAllowed":false}}"#
        );
        self.write("repo.json", &answer);
    }

    /// Puts a daemon that just started in the running one's place: it knows
    /// what was stored and nothing else.
    pub(in crate::review) fn restart(&mut self) {
        super::stopping(&self.shared);
        self.shared = open(config(self.temp.path(), false));
        self.shared.review.records.load(&self.shared.state.store());
    }

    /// Has the next `repo view` in the Project's checkout wait to be released.
    pub(in crate::review) fn hold_gh(&self) -> Held {
        let git = self.root().join(".git");
        let held = Held(["gh-entered", "gh-held"].map(|name| git.join(name)));
        let made = Command::new("mkfifo").args(&held.0).status().unwrap();
        assert!(made.success());
        held
    }

    /// How many times `gh` was asked which repository a checkout is.
    pub(in crate::review) fn lookups(&self) -> usize {
        let log = self.log();
        log.lines()
            .filter(|line| line.starts_with("repo view --json "))
            .count()
    }

    /// The fake `gh`'s calls, one per line.
    pub(in crate::review) fn log(&self) -> String {
        fs::read_to_string(self.gh.join("log")).unwrap_or_default()
    }

    /// Pushes a commit to origin's `main`, as GitHub's merge would.
    pub(in crate::review) fn merge_on_github(&self) {
        fs::write(self.seed.join("merged.txt"), "merged\n").unwrap();
        git(&self.seed, &["add", "."]);
        let commit = ["commit", "--quiet", "--allow-empty", "--message", "merged"];
        git(&self.seed, &commit);
        git(&self.seed, &["push", "--quiet", "origin", "main"]);
    }
}

/// A `repo view` held open: the pipe that says it began and the one it waits on.
#[derive(Debug)]
pub(in crate::review) struct Held([PathBuf; 2]);

impl Held {
    /// Waits until `gh` runs.
    pub(in crate::review) async fn entered(&self) {
        let entered = self.0[0].clone();
        let read = tokio::task::spawn_blocking(move || fs::read(entered).unwrap());
        tokio::time::timeout(crate::PATIENCE, read)
            .await
            .unwrap()
            .unwrap();
    }

    /// Lets `gh` answer, and every later call run through.
    pub(in crate::review) async fn release(self) {
        let [_, held] = self.0;
        tokio::task::spawn_blocking(move || {
            fs::write(&held, "go").unwrap();
            fs::remove_file(held).unwrap();
        })
        .await
        .unwrap();
    }
}
