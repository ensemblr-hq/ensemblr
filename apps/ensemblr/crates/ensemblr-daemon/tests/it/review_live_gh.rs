//! Ensemblr's daemon against the real `gh` and GitHub (phase 10 plan §6
//! "done when" #6): `just ensemblr-test-live-gh`. It needs a scratch
//! repository the user owns, named by `ENSEMBLR_LIVE_GH_REPO`
//! (`owner/name`), and the installed, signed-in `gh`; it pushes a branch,
//! opens and squash-merges a pull request there, and deletes the branch.
//! Ignored, and skips without the variable; `check` and CI never run it.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr as _;

use ensemblr_core::WorkspaceId;
use ensemblr_core::paths::Places;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::{LocalBaseSync, MergeMethod, MergeOutcome};
use ensemblr_daemon::Config;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    NewWorkspace, Request, Response, ReviewRequest, ReviewResponse, SourceRequest,
};

/// A command without the `ENSEMBLR_*` this process inherited.
fn command(program: &str, dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new(program);
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    let output = command.current_dir(dir).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{program} {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

async fn review(daemon: &InProcess, request: ReviewRequest) -> ReviewResponse {
    match daemon.request(Request::Review(request)).await {
        Ok(Response::Review(answer)) => answer,
        other => panic!("a review request answered {other:?}"),
    }
}

/// The scratch repository cloned into `top`, on a branch of the test's
/// own, and its default branch.
fn clone(repository: &str, top: &Path) -> (PathBuf, String) {
    let root = top.join("scratch");
    command(
        "gh",
        top,
        &["repo", "clone", repository, root.to_str().unwrap()],
    );
    command(
        "git",
        &root,
        &["checkout", "--quiet", "-b", "ensemblr-live-root"],
    );
    let default = command(
        "gh",
        &root,
        &[
            "repo",
            "view",
            "--json",
            "defaultBranchRef",
            "--jq",
            ".defaultBranchRef.name",
        ],
    );
    (root, default)
}

/// A daemon in `top` with `root` as its Project and one Workspace, whose
/// branch has a commit: the Workspace, its branch and its worktree.
async fn open_workspace(top: &Path, root: &Path) -> (InProcess, WorkspaceId, String, PathBuf) {
    let config = Config {
        git_env: vec![(OsString::from("GIT_CONFIG_NOSYSTEM"), OsString::from("1"))],
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    };
    let daemon = InProcess::open(config).unwrap();
    let Ok(Response::Project { project }) = daemon
        .request(Request::AddProject {
            path: root.to_owned(),
        })
        .await
    else {
        panic!("no Project");
    };
    let new = NewWorkspace {
        id: None,
        project: project.id,
        source: SourceRequest::DefaultBranch,
        base: None,
        name: None,
        prompt: None,
    };
    let Ok(Response::Workspace { summary, .. }) =
        daemon.request(Request::CreateWorkspace(new)).await
    else {
        panic!("no Workspace");
    };
    let branch = summary.branch.as_str().to_owned();
    let listed = command("git", root, &["worktree", "list", "--porcelain"]);
    let mut path = None;
    let mut worktree = None;
    for line in listed.lines() {
        if let Some(found) = line.strip_prefix("worktree ") {
            path = Some(PathBuf::from(found));
        } else if line == format!("branch refs/heads/{branch}") {
            worktree.clone_from(&path);
        }
    }
    let worktree = worktree.expect("the Workspace's worktree");
    std::fs::write(worktree.join("ensemblr-live.txt"), format!("{branch}\n")).unwrap();
    command("git", &worktree, &["add", "."]);
    command(
        "git",
        &worktree,
        &["commit", "--quiet", "--message", "Ensemblr's live test"],
    );
    (daemon, summary.id, branch, worktree)
}

#[tokio::test]
#[ignore = "pushes to and merges in a real GitHub repository: just ensemblr-test-live-gh"]
async fn a_branch_is_pushed_opened_checked_merged_and_its_base_fast_forwarded() {
    let Ok(repository) = std::env::var("ENSEMBLR_LIVE_GH_REPO") else {
        eprintln!("ENSEMBLR_LIVE_GH_REPO isn't set: nothing to test against");
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let (root, default) = clone(&repository, temp.path());
    let (daemon, workspace, branch, worktree) = open_workspace(temp.path(), &root).await;

    assert_eq!(
        review(&daemon, ReviewRequest::Push { workspace }).await,
        ReviewResponse::Pushed { set_upstream: true }
    );
    let body = "Opened and merged by `just ensemblr-test-live-gh`.";
    let title = "Ensemblr's live test";
    let create = [
        "pr",
        "create",
        "--repo",
        &repository,
        "--head",
        &branch,
        "--base",
        &default,
    ];
    let mut create = create.to_vec();
    create.extend(["--title", title, "--body", body]);
    command("gh", &worktree, &create);
    let refreshed = daemon
        .request(Request::Review(ReviewRequest::RefreshPullRequest {
            workspace,
        }))
        .await;
    assert_eq!(refreshed, Ok(Response::Done));
    let ReviewResponse::MergePreview { preview } =
        review(&daemon, ReviewRequest::PreviewMerge { workspace }).await
    else {
        panic!("no preview");
    };
    eprintln!("preview: {preview:#?}");
    let head = CommitId::from_str(&command("git", &worktree, &["rev-parse", "HEAD"])).unwrap();
    assert_eq!(preview.head, head);

    let merged = review(
        &daemon,
        ReviewRequest::MergePullRequest {
            workspace,
            method: MergeMethod::Squash,
            override_checks: !preview.blockers.is_empty(),
            expected_head: head,
        },
    )
    .await;

    // The remote branch goes whatever the merge did; gh may have taken it.
    let mut delete = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            delete.env_remove(name);
        }
    }
    let _deleted = delete
        .current_dir(&root)
        .args(["push", "--quiet", "origin", "--delete", &branch])
        .status();
    let ReviewResponse::Merged {
        outcome: MergeOutcome::Merged { base, .. },
    } = merged
    else {
        panic!("the merge answered {merged:?}");
    };
    assert_eq!(base, LocalBaseSync::FastForwarded);
    assert_eq!(
        command(
            "git",
            &root,
            &["rev-parse", &format!("refs/heads/{default}")]
        ),
        command(
            "git",
            &root,
            &["rev-parse", &format!("refs/remotes/origin/{default}")]
        )
    );
    daemon.close();
}
