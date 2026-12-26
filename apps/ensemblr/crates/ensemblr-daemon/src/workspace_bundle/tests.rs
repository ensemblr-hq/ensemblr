//! The Workspace bundle between two clones of one temporary origin: written
//! on one, applied and checked out on the other. No test touches the
//! network or the user's git config.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use ensemblr_core::bundle::BundleRecord;
use ensemblr_core::paths::Places;
use ensemblr_core::{BaseBranch, BranchName, WorkspaceId};
use ensemblr_host::files::{Staged, private_directory};

use super::bundle::{self, Written};
use super::git::Git;
use crate::config::Config;
use crate::git::WorkspaceGit;
use crate::git::read::tests::git;

/// A daemon configuration with its places under `top`, git isolated and no
/// Harnesses or watching.
fn config(top: &Path) -> Config {
    Config {
        git_env: crate::GIT_ENV
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect(),
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    }
}

/// A bare origin with `main`: a README, a source file, an old and a gone
/// file, and a `.gitignore` that ignores `.env` and `node_modules/`.
fn origin(top: &Path) -> PathBuf {
    let origin = top.join("origin.git");
    fs::create_dir_all(&origin).unwrap();
    git(
        &origin,
        &["init", "--quiet", "--bare", "--initial-branch", "main"],
    );
    let seed = top.join("seed");
    git(
        top,
        &[
            "clone",
            "--quiet",
            origin.to_str().unwrap(),
            seed.to_str().unwrap(),
        ],
    );
    git(&seed, &["checkout", "--quiet", "-b", "main"]);
    fs::write(seed.join(".gitignore"), ".env\nnode_modules/\n").unwrap();
    fs::write(seed.join("README.md"), "demo\n").unwrap();
    fs::write(seed.join("old.txt"), "to be renamed\n").unwrap();
    fs::write(seed.join("gone.txt"), "to be deleted\n").unwrap();
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "--message", "first"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);
    origin
}

/// A clone of `origin` named `name` under `top`.
fn clone(top: &Path, origin: &Path, name: &str) -> PathBuf {
    let path = top.join(name);
    git(
        top,
        &[
            "clone",
            "--quiet",
            origin.to_str().unwrap(),
            path.to_str().unwrap(),
        ],
    );
    path
}

fn place_of(root: &Path) -> WorkspaceGit {
    WorkspaceGit {
        worktree: root.to_owned(),
        git_dir: root.join(".git"),
        common_dir: root.join(".git"),
        remote: "origin".to_owned(),
        base: Some(BaseBranch::new("origin/main").unwrap()),
        request: None,
    }
}

/// Every file under `dir` but `.git`, with its bytes or link target.
fn files_of(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(at) = pending.pop() {
        for entry in fs::read_dir(&at).unwrap().flatten() {
            let path = entry.path();
            let name = path
                .strip_prefix(dir)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if name == ".git" {
                continue;
            }
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_symlink() {
                found.push((
                    name,
                    fs::read_link(&path)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned()
                        .into_bytes(),
                ));
            } else {
                found.push((name, fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

/// Writes the bundle of `workspace`'s clone at `from` on `branch` under `top`,
/// applies it to the clone at `to` and checks it out there. Returns the
/// bundle's record.
async fn carry(
    top: &Path,
    (from, to): (&Path, &Path),
    workspace: WorkspaceId,
    branch: &BranchName,
) -> BundleRecord {
    let config = config(top);
    let staging = top.join("bundle-tmp");
    private_directory(&staging).unwrap();
    let source = Git {
        config: &config,
        dir: from,
    };
    let place = place_of(from);
    let now = bundle::now(source, &place, workspace, branch, (false, &staging))
        .await
        .unwrap();
    let mut staged = Staged::default();
    let Written { record, file } = bundle::write(
        source,
        (&place, workspace, branch),
        &now,
        &[],
        (&staging, &mut staged),
    )
    .await
    .unwrap();
    let target = Git {
        config: &config,
        dir: to,
    };
    bundle::apply(target, workspace, &record, &file)
        .await
        .unwrap();
    bundle::check_out(target, &record.branch, &record.head, &record.wip)
        .await
        .unwrap();
    record
}

fn status(worktree: &Path) -> String {
    git(
        worktree,
        &["status", "--porcelain=v2", "--untracked-files=all"],
    )
}

#[tokio::test]
async fn a_workspace_with_commits_changes_and_untracked_files_arrives_the_same() {
    let temp = tempfile::tempdir().unwrap();
    let origin = origin(temp.path());
    let (one, two) = (
        clone(temp.path(), &origin, "one"),
        clone(temp.path(), &origin, "two"),
    );
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
    let branch = BranchName::new("octocat/work").unwrap();
    git(&one, &["checkout", "--quiet", "-b", branch.as_str()]);
    for n in 1..=3 {
        fs::write(one.join(format!("commit{n}.txt")), format!("{n}\n")).unwrap();
        git(&one, &["add", "."]);
        git(&one, &["commit", "--quiet", "-m", &format!("commit {n}")]);
        let checkpoint = format!("refs/ensemblr/checkpoints/{workspace}/{n}");
        git(&one, &["update-ref", &checkpoint, "HEAD"]);
    }
    fs::write(one.join("README.md"), "demo, changed\n").unwrap();
    git(&one, &["mv", "old.txt", "new.txt"]);
    fs::remove_file(one.join("gone.txt")).unwrap();
    fs::create_dir_all(one.join("deep/er")).unwrap();
    fs::write(one.join("deep/er/new.rs"), "fn new() {}\n").unwrap();
    fs::write(one.join("run.sh"), "#!/bin/sh\n").unwrap();
    fs::set_permissions(one.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    symlink("README.md", one.join("link")).unwrap();
    fs::write(one.join(".env"), "SECRET=1\n").unwrap();

    carry(temp.path(), (&one, &two), workspace, &branch).await;

    assert_eq!(git(&two, &["branch", "--show-current"]), branch.as_str());
    assert_eq!(
        git(&two, &["rev-parse", "HEAD"]),
        git(&one, &["rev-parse", "HEAD"])
    );
    // `git mv` staged the rename there; here it comes back unstaged.
    git(&one, &["reset", "--quiet"]);
    assert_eq!(status(&two), status(&one));
    assert_eq!(git(&two, &["diff", "--cached", "--name-only"]), "");
    let without_ignored = files_of(&one)
        .into_iter()
        .filter(|(name, _)| name != ".env")
        .collect::<Vec<_>>();
    assert_eq!(files_of(&two), without_ignored);
    let checkpoints = |dir: &Path| {
        git(
            dir,
            &[
                "for-each-ref",
                &format!("refs/ensemblr/checkpoints/{workspace}/"),
            ],
        )
    };
    assert_eq!(checkpoints(&two), checkpoints(&one));
}

#[tokio::test]
async fn hooks_and_signing_in_either_clone_dont_stop_a_bundle() {
    let temp = tempfile::tempdir().unwrap();
    let origin = origin(temp.path());
    let (one, two) = (
        clone(temp.path(), &origin, "one"),
        clone(temp.path(), &origin, "two"),
    );
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
    let branch = BranchName::new("octocat/work").unwrap();
    git(&one, &["checkout", "--quiet", "-b", branch.as_str()]);
    let hooks = temp.path().join("hooks");
    fs::create_dir_all(&hooks).unwrap();
    for hook in [
        "pre-commit",
        "post-checkout",
        "reference-transaction",
        "post-index-change",
    ] {
        fs::write(hooks.join(hook), "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(hooks.join(hook), fs::Permissions::from_mode(0o755)).unwrap();
    }
    for clone in [&one, &two] {
        git(
            clone,
            &["config", "core.hooksPath", hooks.to_str().unwrap()],
        );
        git(clone, &["config", "commit.gpgSign", "true"]);
        git(clone, &["config", "gpg.program", "false"]);
    }
    fs::write(one.join("work.txt"), "work\n").unwrap();

    carry(temp.path(), (&one, &two), workspace, &branch).await;

    assert_eq!(fs::read_to_string(two.join("work.txt")).unwrap(), "work\n");
}

#[test]
fn a_context_that_is_itself_a_link_is_skipped_not_walked() {
    let temp = tempfile::tempdir().unwrap();
    let (worktree, outside) = (temp.path().join("worktree"), temp.path().join("outside"));
    fs::create_dir_all(&worktree).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("id_ed25519"), "private").unwrap();
    symlink(&outside, worktree.join(".context")).unwrap();

    let walked = super::walk(&worktree.join(".context"), "").unwrap();

    assert_eq!(walked.files.len(), 0);
    assert_eq!(walked.skipped, [".context"]);
}
