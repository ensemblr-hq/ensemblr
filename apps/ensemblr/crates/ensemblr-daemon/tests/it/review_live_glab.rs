//! Ensemblr's daemon against the real `glab` and GitLab (phase 10 plan §6
//! "done when" #6): `just ensemblr-test-live-glab`. It needs a scratch
//! repository the user owns, named by `ENSEMBLR_LIVE_GLAB_REPO`
//! (`owner/name`), and the installed, signed-in `glab`; it pushes a branch,
//! opens and squash-merges a pull request there, and deletes the branch.
//! Ignored, and skips without the variable; `check` and CI never run it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::{Path, PathBuf};
use std::str::FromStr as _;
use std::time::{Duration, Instant};

use crate::review_live_gh::{open_workspace, review};
use crate::support::live_forge::{assert_fast_forwarded, command_with, delete_remote_branch};
use ensemblr_core::WorkspaceId;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::{LocalBaseSync, MergeMethod, MergeOutcome};
use ensemblr_core::review::pr::{Check, CheckState};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{Request, Response, ReviewRequest, ReviewResponse};
use serde_json::Value;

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

/// [`live_forge::command`](command_with), with `GITLAB_HOST` set for `glab` to
/// the host of `ENSEMBLR_LIVE_GLAB_REPO`.
fn command(program: &str, dir: &Path, args: &[&str]) -> String {
    if program != "glab" {
        return command_with(program, dir, args, &[]);
    }
    let repository = std::env::var("ENSEMBLR_LIVE_GLAB_REPO").unwrap();
    let (host, _) = repository_parts(&repository);
    command_with(program, dir, args, &[("GITLAB_HOST", &host)])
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

/// The longest the daemon may trail GitLab in showing that a pipeline passed
/// (phase 28).
const STATUS_LAG: Duration = Duration::from_secs(15);

/// The longest a pipeline, and then the merge request, may take to be ready.
const READY_DEADLINE: Duration = Duration::from_mins(10);

/// Every item of the list `api` answers at `path`, read page by page until one
/// comes back short. Panics on an answer that is no list.
fn every_page(api: impl Fn(String) -> Value, path: &str) -> Vec<Value> {
    let mut items = Vec::new();
    for page in 1.. {
        let batch = api(format!("{path}?per_page=100&page={page}"));
        let batch = batch.as_array().unwrap();
        items.extend_from_slice(batch);
        if batch.len() < 100 {
            break;
        }
    }
    items
}

/// Whether `checks` shows each of GitLab's `jobs`, found by its link, in the
/// state its status and `allow_failure` call for. Panics on a job without a
/// link.
fn shows(checks: &[Check], jobs: &[Value]) -> bool {
    jobs.iter().all(|job| {
        let state = match job["status"].as_str() {
            Some("success") => CheckState::Pass,
            Some("failed") if job["allow_failure"] == true => CheckState::Warning,
            Some("failed") => CheckState::Fail,
            Some("manual") => CheckState::Manual,
            Some("canceled" | "canceling") => CheckState::Cancelled,
            Some("skipped") => CheckState::Skipped,
            _ => CheckState::Pending,
        };
        let link = job["web_url"].as_str().unwrap();
        checks
            .iter()
            .any(|check| check.state == state && check.link.as_deref() == Some(link))
    })
}

#[test]
fn an_allowed_failure_is_shown_only_as_a_warning() {
    let jobs = [serde_json::json!({
        "status": "failed",
        "allow_failure": true,
        "web_url": "https://gitlab.example/job/1",
    })];
    let check = |state| Check {
        name: "lint".to_owned(),
        state,
        required: None,
        link: Some("https://gitlab.example/job/1".to_owned()),
        workflow: None,
    };

    assert!(shows(&[check(CheckState::Warning)], &jobs));
    assert!(!shows(&[check(CheckState::Pending)], &jobs));
    assert!(!shows(&[], &jobs));
}

/// Waits for GitLab to pass the pipeline of `workspace`'s merge request on
/// `repository`, read from `worktree`, and for `daemon`'s checks to show every
/// job and bridge of it in the state GitLab gives it. A project without a
/// `.gitlab-ci.yml` or a pipeline has nothing to show. Panics after
/// [`READY_DEADLINE`], when the checks trail the pass by [`STATUS_LAG`], or
/// when a passed pipeline lists no job.
async fn pipeline_shown(
    daemon: &InProcess,
    workspace: WorkspaceId,
    repository: &str,
    worktree: &Path,
) {
    let (host, project) = repository_parts(repository);
    let encoded: String = url::form_urlencoded::byte_serialize(project.as_bytes()).collect();
    let api = |path: String| -> Value {
        let args = ["api", "--hostname", &host, &path];
        serde_json::from_str(&command("glab", worktree, &args)).unwrap()
    };
    let deadline = Instant::now() + READY_DEADLINE;
    let expects_ci = worktree.join(".gitlab-ci.yml").exists();
    let number = daemon.pull_request(workspace).await.unwrap().pr.number;
    let mut passed: Option<(Vec<Value>, Instant)> = None;
    loop {
        if passed.is_none() {
            let mr = api(format!("projects/{encoded}/merge_requests/{number}"));
            let pipeline = &mr["head_pipeline"];
            if pipeline.is_null() && !expects_ci {
                return;
            }
            if pipeline["status"] == "success" {
                let seen = Instant::now();
                let jobs: Vec<Value> = ["jobs", "bridges"]
                    .iter()
                    .flat_map(|kind| {
                        let path = format!(
                            "projects/{}/pipelines/{}/{kind}",
                            pipeline["project_id"], pipeline["id"]
                        );
                        every_page(api, &path)
                    })
                    .collect();
                assert!(!jobs.is_empty(), "a passed pipeline lists no job");
                passed = Some((jobs, seen));
            }
        }
        assert_eq!(
            daemon
                .request(Request::Review(ReviewRequest::RefreshPullRequest {
                    workspace
                }))
                .await,
            Ok(Response::Done)
        );
        if let Some((jobs, seen)) = &passed {
            let checks = daemon.pull_request(workspace).await.unwrap().checks;
            let shown = shows(&checks, jobs);
            assert!(
                seen.elapsed() <= STATUS_LAG,
                "the daemon trails GitLab's passed pipeline: {checks:?}"
            );
            if shown {
                return;
            }
        }
        assert!(
            Instant::now() < deadline,
            "the pipeline did not pass within {READY_DEADLINE:?}"
        );
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

/// Waits until `daemon`'s merge preview of `workspace` has no blocker. Panics
/// after [`READY_DEADLINE`].
async fn merge_ready(daemon: &InProcess, workspace: WorkspaceId) {
    let deadline = Instant::now() + READY_DEADLINE;
    loop {
        let ReviewResponse::MergePreview { preview } =
            review(daemon, ReviewRequest::PreviewMerge { workspace }).await
        else {
            panic!("no preview");
        };
        if preview.blockers.is_empty() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the merge request stayed blocked: {:?}",
            preview.blockers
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
    pipeline_shown(&daemon, workspace, &repository, &worktree).await;
    merge_ready(&daemon, workspace).await;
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
    delete_remote_branch(&root, &branch);
    assert_eq!(base, LocalBaseSync::FastForwarded);
    assert_fast_forwarded(&root, &default);
    daemon.close();
}
