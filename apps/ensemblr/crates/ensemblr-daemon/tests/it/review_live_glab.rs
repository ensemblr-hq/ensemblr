//! Ensemblr's daemon against the real `glab` and GitLab (phase 10 plan §6
//! "done when" #6): `just ensemblr-test-live-glab`. It needs a scratch
//! repository the user owns, named by `ENSEMBLR_LIVE_GLAB_REPO`
//! (`owner/name`), and the installed, signed-in `glab`; it pushes a branch,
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

/// Splits the configured `repository` into its authority and project path.
/// Defaults a bare owner/path to gitlab.com and panics on malformed addresses.
fn repository_parts(repository: &str) -> (String, String) {
    let address = if repository.contains("://") {
        repository.to_owned()
    } else if repository
        .split('/')
        .next()
        .is_some_and(|host| host.contains('.'))
    {
        format!("https://{repository}")
    } else {
        format!("https://gitlab.com/{repository}")
    };
    ensemblr_core::project_key::authority_and_path(&address).unwrap()
}

/// Runs `program` with `args` in `dir`, removing inherited agent variables,
/// and returns trimmed stdout. Panics when the command fails.
fn command(program: &str, dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new(program);
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    if program == "glab" {
        let repository = std::env::var("ENSEMBLR_LIVE_GLAB_REPO").unwrap();
        let (host, _) = repository_parts(&repository);
        command.env("GITLAB_HOST", host);
    }
    let output = command.current_dir(dir).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{program} {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// Sends request to daemon and returns its review response.
async fn review(daemon: &InProcess, request: ReviewRequest) -> ReviewResponse {
    match daemon.request(Request::Review(request)).await {
        Ok(Response::Review(answer)) => answer,
        other => panic!("a review request answered {other:?}"),
    }
}

/// Clones `repository` into `top` and returns its checkout and default branch.
/// Panics on malformed addresses or failed commands.
fn clone(repository: &str, top: &Path) -> (PathBuf, String) {
    let (_, path) = repository_parts(repository);
    let root = top.join("scratch");
    command(
        "glab",
        top,
        &["repo", "clone", &path, root.to_str().unwrap()],
    );
    command(
        "git",
        &root,
        &["checkout", "--quiet", "-b", "ensemblr-live-root"],
    );
    let default = command(
        "git",
        &root,
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
    )
    .strip_prefix("origin/")
    .unwrap()
    .to_owned();
    (root, default)
}

/// Opens an in-process daemon in `top` with `root` as its Project and a committed
/// Workspace. Returns the daemon, Workspace id, branch and worktree; panics on failure.
async fn open_workspace(top: &Path, root: &Path) -> (InProcess, WorkspaceId, String, PathBuf) {
    let config = Config {
        git_env: vec![(OsString::from("GIT_CONFIG_NOSYSTEM"), OsString::from("1"))],
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs"))).without_file_watching()
    };
    let daemon = InProcess::open(config).unwrap();
    let project = match daemon
        .request(Request::AddProject {
            path: root.to_owned(),
        })
        .await
    {
        Ok(Response::Project { project }) => project,
        other => panic!("adding the live Project answered {other:?}"),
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

/// The longest the daemon may trail GitLab in showing that a pipeline passed
/// (phase 28).
const STATUS_LAG: std::time::Duration = std::time::Duration::from_secs(15);

/// Waits for `workspace` merge blockers through `daemon` while reading current
/// pipeline jobs on `repository` from `worktree`. Panics after ten minutes, or
/// when a blocker outlives the pipeline's success by [`STATUS_LAG`].
async fn pipeline_ready(
    daemon: &InProcess,
    workspace: WorkspaceId,
    repository: &str,
    worktree: &Path,
) {
    use std::time::{Duration, Instant};
    let (host, project) = repository_parts(repository);
    let encoded: String = url::form_urlencoded::byte_serialize(project.as_bytes()).collect();
    let deadline = Instant::now() + Duration::from_mins(10);
    let expects_ci = worktree.join(".gitlab-ci.yml").exists();
    let mut passed = None;
    loop {
        let ReviewResponse::MergePreview { preview } =
            review(daemon, ReviewRequest::PreviewMerge { workspace }).await
        else {
            panic!("no preview");
        };
        let path = format!("projects/{encoded}/merge_requests/{}", preview.pr.number);
        let mr: serde_json::Value = serde_json::from_str(&command(
            "glab",
            worktree,
            &["api", "--hostname", &host, &path],
        ))
        .unwrap();
        if let Some(pipeline) = mr.get("head_pipeline").filter(|p| p.is_object()) {
            let pid = pipeline["project_id"]
                .as_u64()
                .unwrap_or_else(|| mr["source_project_id"].as_u64().unwrap());
            let id = pipeline["id"].as_u64().unwrap();
            let jobs: Vec<serde_json::Value> = serde_json::from_str(&command(
                "glab",
                worktree,
                &[
                    "api",
                    "--hostname",
                    &host,
                    &format!("projects/{pid}/pipelines/{id}/jobs?per_page=100"),
                ],
            ))
            .unwrap();
            eprintln!(
                "GitLab pipeline {}: {} jobs, status {}",
                id,
                jobs.len(),
                pipeline["status"]
            );
            if pipeline["status"] == "success" {
                passed.get_or_insert_with(Instant::now);
            }
            assert!(
                passed.is_none_or(|at| at.elapsed() <= STATUS_LAG),
                "the daemon trails GitLab's passed pipeline: {:?}",
                preview.blockers
            );
            if preview.blockers.is_empty() {
                return;
            }
        } else if !expects_ci && preview.blockers.is_empty() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "required checks did not pass within 600 seconds"
        );
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

/// Exercises push, merge request checks, squash merge and local base sync on the configured scratch project.
#[tokio::test]
#[ignore = "pushes to and merges in a real GitLab repository: just ensemblr-test-live-glab"]
async fn a_branch_is_pushed_opened_checked_merged_and_its_base_fast_forwarded() {
    let Ok(repository) = std::env::var("ENSEMBLR_LIVE_GLAB_REPO") else {
        eprintln!("ENSEMBLR_LIVE_GLAB_REPO isn't set: nothing to test against");
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let repository = if repository
        .split('/')
        .next()
        .is_some_and(|host| host.contains('.'))
    {
        repository
    } else {
        format!("gitlab.com/{repository}")
    };
    let (root, default) = clone(&repository, temp.path());
    let (daemon, workspace, branch, worktree) = open_workspace(temp.path(), &root).await;

    assert_eq!(
        review(&daemon, ReviewRequest::Push { workspace }).await,
        ReviewResponse::Pushed { set_upstream: true }
    );
    let body = "Opened and merged by `just ensemblr-test-live-glab`.";
    let title = "Ensemblr's live test";
    let (_, path) = repository_parts(&repository);
    let create = [
        "mr",
        "create",
        "--repo",
        &path,
        "--source-branch",
        &branch,
        "--target-branch",
        &default,
    ];
    let mut create = create.to_vec();
    create.extend(["--title", title, "--description", body, "--yes"]);
    command("glab", &worktree, &create);
    assert_eq!(
        daemon
            .request(Request::Review(ReviewRequest::RefreshPullRequest {
                workspace
            }))
            .await,
        Ok(Response::Done)
    );
    pipeline_ready(&daemon, workspace, &repository, &worktree).await;
    let ReviewResponse::MergePreview { preview } =
        review(&daemon, ReviewRequest::PreviewMerge { workspace }).await
    else {
        panic!("no preview");
    };
    assert!(!preview.override_available);
    assert!(preview.merge_policy.is_some());
    let head = CommitId::from_str(&command("git", &worktree, &["rev-parse", "HEAD"])).unwrap();
    assert_eq!(preview.head, head);

    let merged = review(
        &daemon,
        ReviewRequest::MergePullRequest {
            workspace,
            method: MergeMethod::Squash,
            override_checks: false,
            expected_head: head,
        },
    )
    .await;

    let ReviewResponse::Merged {
        outcome: MergeOutcome::Merged { base, .. },
    } = merged
    else {
        panic!("the merge answered {merged:?}");
    };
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
