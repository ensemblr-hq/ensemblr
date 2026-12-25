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

use ensemblr_core::WorkspaceId;
use ensemblr_core::paths::Places;
use ensemblr_protocol::{NewWorkspace, Request, Response, SourceRequest};
use tempfile::TempDir;

use crate::config::Config;
use crate::ops;
use crate::shared::Shared;

const FAKE_GH: &str = include_str!("../../../tests/it/support/fake-gh");
const REVIEW_GH: &str = include_str!("../../../tests/it/support/review-gh");

const GIT_ENV: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "Test"),
    ("GIT_AUTHOR_EMAIL", "test@example.com"),
    ("GIT_COMMITTER_NAME", "Test"),
    ("GIT_COMMITTER_EMAIL", "test@example.com"),
];

/// The pull request the fixture opens.
pub(in crate::review) const NUMBER: u64 = 7;

/// Runs `git args` in `dir`, which must succeed; what it printed.
pub(in crate::review) fn git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    let output = command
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
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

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
        git_env: GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        watch_files,
        ..Config::new(Places::under(&top.join("dirs")))
    }
}

fn executable(path: &Path, text: &str) {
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
            gh.join("repo.json"),
            r#"{"nameWithOwner":"octocat/demo","url":"https://github.com/octocat/demo","squashMergeAllowed":true,"mergeCommitAllowed":true,"rebaseMergeAllowed":false}"#,
        )
        .unwrap();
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

        let shared = Shared::open(config(&top, watch_files)).unwrap();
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

    /// The fake `gh`'s calls, one per line.
    pub(in crate::review) fn log(&self) -> String {
        fs::read_to_string(self.gh.join("log")).unwrap_or_default()
    }

    /// Pushes a commit to origin's `main`, as GitHub's merge would.
    pub(in crate::review) fn merge_on_github(&self) {
        fs::write(self.seed.join("merged.txt"), "merged\n").unwrap();
        git(&self.seed, &["add", "."]);
        git(&self.seed, &["commit", "--quiet", "--message", "merged"]);
        git(&self.seed, &["push", "--quiet", "origin", "main"]);
    }
}
