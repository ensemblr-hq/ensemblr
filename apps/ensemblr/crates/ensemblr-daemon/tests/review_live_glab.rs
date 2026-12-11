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

use ensemblr_client::{Client, FeedEvent};
use ensemblr_core::WorkspaceId;
use ensemblr_core::paths::Places;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::{LocalBaseSync, MergeMethod, MergeOutcome};
use ensemblr_daemon::Config;
use ensemblr_daemon::Daemon;
use ensemblr_protocol::{ChecksWant, NewWorkspace, ReviewRequest, ReviewResponse, SourceRequest};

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

/// Sends request to daemon and returns its review response.
async fn review(daemon: &Client, request: ReviewRequest) -> ReviewResponse {
    match request {
        ReviewRequest::Push { workspace } => ReviewResponse::Pushed {
            set_upstream: daemon.push(workspace).await.unwrap(),
        },
        ReviewRequest::PreviewMerge { workspace } => ReviewResponse::MergePreview {
            preview: daemon.preview_merge(workspace).await.unwrap(),
        },
        ReviewRequest::MergePullRequest {
            workspace,
            method,
            override_checks,
            expected_head,
        } => ReviewResponse::Merged {
            outcome: daemon
                .merge_pull_request(workspace, method, override_checks, expected_head)
                .await
                .unwrap(),
        },
        _ => panic!("unsupported live-test action"),
    }
}

/// The scratch repository cloned into `top`, on a branch of the test's
/// own, and its default branch.
fn clone(repository: &str, top: &Path) -> (PathBuf, String) {
    let root = top.join("scratch");
    command(
        "glab",
        top,
        &["repo", "clone", repository, root.to_str().unwrap()],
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

/// A daemon in `top` with `root` as its Project and one Workspace, whose
/// branch has a commit: the Workspace, its branch and its worktree.
async fn open_workspace(top: &Path, root: &Path) -> (Daemon, Client, WorkspaceId, String, PathBuf) {
    let config = Config {
        git_env: vec![(OsString::from("GIT_CONFIG_NOSYSTEM"), OsString::from("1"))],
        harnesses: false,
        ..Config::new(Places::under(&top.join("dirs")))
    };
    let server = Daemon::start(config).await.unwrap();
    let daemon = Client::connect(server.socket(), "GitLab live test")
        .await
        .unwrap();
    let project = daemon.add_project(root).await.unwrap();
    let new = NewWorkspace {
        id: None,
        project: project.id,
        source: SourceRequest::DefaultBranch,
        base: None,
        name: None,
        prompt: None,
    };
    let summary = daemon.create_workspace(new).await.unwrap().summary;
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
    (server, daemon, summary.id, branch, worktree)
}

/// Maps pipeline `job` status to its expected Checks state.
fn expected_job(job: &serde_json::Value) -> ensemblr_core::review::pr::CheckState {
    use ensemblr_core::review::pr::CheckState;
    match job["status"].as_str().unwrap() {
        "success" => CheckState::Pass,
        "failed" if job["allow_failure"] == true => CheckState::Warning,
        "failed" => CheckState::Fail,
        "manual" => CheckState::Manual,
        "skipped" => CheckState::Skipped,
        "canceled" | "canceling" => CheckState::Cancelled,
        _ => CheckState::Pending,
    }
}

/// Waits for `workspace`'s required checks through `daemon`, checking fresh pipeline jobs on `repository` at `worktree` within 15 seconds of reading GitLab.
async fn pipeline_ready(
    daemon: &Client,
    workspace: WorkspaceId,
    repository: &str,
    worktree: &Path,
) {
    use ensemblr_core::review::pr::CheckState;
    use std::time::{Duration, Instant};
    let (host, project) = repository.split_once('/').unwrap();
    let encoded: String = url::form_urlencoded::byte_serialize(project.as_bytes()).collect();
    let deadline = Instant::now() + Duration::from_secs(600);
    let expects_ci = worktree.join(".gitlab-ci.yml").exists();
    let mut feed = daemon
        .subscribe_checks(
            workspace,
            ChecksWant {
                threads: false,
                deployment: false,
            },
        )
        .await
        .unwrap();
    daemon.app_visibility(Some(workspace), true).await.unwrap();
    let mut latest = feed.start().clone();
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
            &["api", "--hostname", host, &path],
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
                    host,
                    &format!("projects/{pid}/pipelines/{id}/jobs?per_page=100"),
                ],
            ))
            .unwrap();
            let observed = Instant::now();
            let wanted = |view: &ensemblr_protocol::ChecksView| {
                view.pr.as_ref().is_some_and(|pr| {
                    jobs.iter().all(|job| {
                        pr.checks.iter().any(|check| {
                            Some(check.name.as_str()) == job["name"].as_str()
                                && (check.state == expected_job(job)
                                    || expected_job(job) == CheckState::Pending)
                        })
                    })
                })
            };
            while pipeline["status"].as_str().is_some_and(|status| {
                matches!(status, "success" | "failed" | "canceled" | "skipped")
            }) && !wanted(&latest)
            {
                let remaining = Duration::from_secs(15).saturating_sub(observed.elapsed());
                match tokio::time::timeout(remaining, feed.next())
                    .await
                    .expect("Checks follows GitLab within 15 seconds")
                    .unwrap()
                {
                    FeedEvent::Changed(view) | FeedEvent::Resubscribed(view) => latest = view,
                    FeedEvent::Disconnected => {}
                }
            }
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

#[tokio::test]
#[ignore = "pushes to and merges in a real GitLab repository: just ensemblr-test-live-glab"]
async fn a_branch_is_pushed_opened_checked_merged_and_its_base_fast_forwarded() {
    let Ok(repository) = std::env::var("ENSEMBLR_LIVE_GLAB_REPO") else {
        eprintln!("ENSEMBLR_LIVE_GLAB_REPO isn't set: nothing to test against");
        return;
    };
    std::fs::create_dir_all(".context/tmp").unwrap();
    let temp = tempfile::tempdir_in(".context/tmp").unwrap();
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
    let (server, daemon, workspace, branch, worktree) = open_workspace(temp.path(), &root).await;

    assert_eq!(
        review(&daemon, ReviewRequest::Push { workspace }).await,
        ReviewResponse::Pushed { set_upstream: true }
    );
    let body = "Opened and merged by `just ensemblr-test-live-glab`.";
    let title = "Ensemblr's live test";
    let create = [
        "mr",
        "create",
        "--repo",
        &repository,
        "--source-branch",
        &branch,
        "--target-branch",
        &default,
    ];
    let mut create = create.to_vec();
    create.extend(["--title", title, "--description", body, "--yes"]);
    command("glab", &worktree, &create);
    daemon.refresh_pull_request(workspace).await.unwrap();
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
    drop(daemon);
    server.shutdown().await;
}
