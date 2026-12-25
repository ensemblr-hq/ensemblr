//! Workspaces from another repository's pull request (ADR 0272): the parent's
//! and the user's own fork's ask nothing and cut a branch at the request's head,
//! a stranger's asks first and leaves nothing behind. The fake `gh` says whose
//! repository is whose; git reaches the fixture's origin under a forge address.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;

use crate::support::review::{REPO, ask, install, prompt, review, session, write};
use crate::support::sessions::eventually;
use crate::support::{self, Fixture, add_project, create, git_ok, git_out, new_workspace};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::prompts::PromptAction;
use ensemblr_core::{Ownership, ProjectId, WorkspaceId};
use ensemblr_daemon::Config;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    Failure, Request, Response, ReviewRequest, ReviewResponse, SourceRequest, WorkspaceSummary,
};

/// The Project's address: the user's fork of `usekaneo/kaneo`.
const KANEO: &str = "https://github.com/psoldunov/kaneo.git";

/// The Project `psoldunov/kaneo`, signed in as `psoldunov`, and request 4's
/// head: a change of `README.md` that conflicts with its `main`.
fn kaneo() -> (Fixture, String) {
    let fixture = Fixture::new();
    fs::write(fixture.gh.join("login"), "psoldunov\n").unwrap();
    fs::write(
        fixture.gh.join("parent.json"),
        r#"{"parent":{"name":"kaneo","owner":{"login":"usekaneo"}}}"#,
    )
    .unwrap();
    let head = fixture.push_head("refs/pull/4/head", "README.md", "theirs\n");
    fs::write(fixture.seed.join("README.md"), "ours\n").unwrap();
    fixture.push_main("ours");
    (fixture, head)
}

/// Writes request 4 as `gh pr view` prints it: `owner`'s `main` at `head`,
/// into `main`; no `owner` for a deleted repository.
fn request_from(fixture: &Fixture, owner: Option<&str>, head: &str) {
    let json = serde_json::json!({
        "number": 4,
        "title": "fix(dev): start only the API and web app by default",
        "url": "https://github.com/psoldunov/kaneo/pull/4",
        "headRefName": "main",
        "baseRefName": "main",
        "isCrossRepository": true,
        "headRefOid": head,
        "author": {"login": "bob"},
        "headRepository": owner.map(|_| serde_json::json!({"name": "kaneo"})),
        "headRepositoryOwner": {"login": owner.unwrap_or_default()},
    });
    write(fixture, "pr-4.json", &json.to_string());
}

/// The daemon on the fork, on the fake Harness.
fn open(fixture: &Fixture) -> InProcess {
    InProcess::open(Config {
        fake: Some(support::sessions::fake(1000.0)),
        ..fixture.config_at(KANEO)
    })
    .unwrap()
}

/// Creates a Workspace from request 4, agreeing to `accepted`.
async fn from_request(
    daemon: &InProcess,
    project: ProjectId,
    accepted: Option<&str>,
) -> Result<WorkspaceSummary, Failure> {
    let source = SourceRequest::PullRequest {
        number: 4,
        accepted: accepted.map(commit),
    };
    create(daemon, new_workspace(project, source))
        .await
        .map(|(summary, _)| summary)
}

/// `text` as a commit's id.
fn commit(text: &str) -> CommitId {
    text.parse().unwrap()
}

/// How many Workspaces `daemon` records.
async fn recorded(daemon: &InProcess) -> usize {
    match daemon
        .request(Request::ListWorkspaces {
            project: None,
            archived: true,
        })
        .await
    {
        Ok(Response::Workspaces { workspaces }) => workspaces.len(),
        other => panic!("ListWorkspaces answered {other:?}"),
    }
}

/// The prompt the Create PR action of `workspace` sends.
async fn create_pr_prompt(daemon: &InProcess, workspace: WorkspaceId) -> String {
    let chat = session(daemon, workspace).await;
    let action = PromptAction::CreatePr {
        draft: false,
        title: String::new(),
        body: String::new(),
    };
    let sent = review(
        daemon,
        ReviewRequest::SendAction {
            workspace,
            session: Some(chat),
            new_id: None,
            action,
        },
    )
    .await;
    assert!(
        matches!(sent, Ok(ReviewResponse::ActionSent { .. })),
        "{sent:?}"
    );
    prompt(daemon, chat).await
}

#[tokio::test]
async fn the_parents_request_asks_nothing_and_its_branch_lands_in_the_fork() {
    let (fixture, head) = kaneo();
    request_from(&fixture, Some("usekaneo"), &head);
    let daemon = open(&fixture);
    install(&fixture);
    write(
        &fixture,
        "repo.json",
        &REPO.replace("octocat/demo", "psoldunov/kaneo"),
    );
    let project = add_project(&daemon, &fixture.root).await;

    let summary = from_request(&daemon, project.id, None).await.unwrap();

    assert_eq!(summary.ownership, Ownership::Cut);
    assert_eq!(
        summary.base.as_ref().map(ensemblr_core::BaseBranch::as_str),
        Some("main")
    );
    let branch = summary.branch.as_str();
    assert!(
        branch.starts_with("psoldunov/") && branch.contains("fix"),
        "{branch}"
    );
    let worktree = fixture.worktree(&summary);
    assert_eq!(git_out(&worktree, &["rev-parse", "HEAD"]), head);
    assert!(!git_ok(&worktree, &["rev-parse", "@{upstream}"]));

    let pushed = review(
        &daemon,
        ReviewRequest::Push {
            workspace: summary.id,
        },
    )
    .await;
    assert_eq!(pushed, Ok(ReviewResponse::Pushed { set_upstream: true }));
    assert_eq!(
        git_out(
            &fixture.origin,
            &["rev-parse", &format!("refs/heads/{branch}")]
        ),
        head
    );
    let text = create_pr_prompt(&daemon, summary.id).await;
    assert!(text.contains("--repo 'psoldunov/kaneo'"), "{text}");
    assert!(text.contains("takes the place of #4"), "{text}");
    ask(
        &daemon,
        ReviewRequest::RefreshPullRequest {
            workspace: summary.id,
        },
    )
    .await
    .unwrap();
    let checked = eventually(async || {
        let log = support::review::log(&fixture);
        let checks: Vec<String> = log
            .lines()
            .filter(|call| call.starts_with("pr view") && call.contains(branch))
            .map(str::to_owned)
            .collect();
        (!checks.is_empty()).then_some(checks)
    })
    .await;
    assert!(
        checked.iter().all(|call| call.contains("psoldunov/kaneo")),
        "{checked:?}"
    );
    let asked = support::review::log(&fixture);
    assert!(
        asked.contains("repo view github.com/psoldunov/kaneo --json parent"),
        "{asked}"
    );
    daemon.close();
}

#[tokio::test]
async fn the_users_own_forks_request_asks_nothing() {
    let (fixture, head) = kaneo();
    request_from(&fixture, Some("PSoldunov"), &head);
    let daemon = open(&fixture);
    let project = add_project(&daemon, &fixture.root).await;

    let summary = from_request(&daemon, project.id, None).await.unwrap();

    assert_eq!(
        git_out(&fixture.worktree(&summary), &["rev-parse", "HEAD"]),
        head
    );
    daemon.close();
}

#[tokio::test]
async fn a_github_login_says_nothing_about_an_owner_on_another_host() {
    let (fixture, head) = kaneo();
    request_from(&fixture, Some("psoldunov"), &head);
    git_ok(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "git@unknown-host:psoldunov/kaneo.git",
        ],
    );
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let refused = from_request(&daemon, project.id, None).await;

    assert!(
        matches!(
            refused,
            Err(Failure::GhFailed {
                command: ensemblr_protocol::GhCommand::RepoView,
                ..
            })
        ),
        "{refused:?}"
    );
    daemon.close();
}

#[tokio::test]
async fn a_strangers_request_asks_and_leaves_nothing_behind() {
    let (fixture, head) = kaneo();
    request_from(&fixture, Some("bob"), &head);
    let daemon = open(&fixture);
    let project = add_project(&daemon, &fixture.root).await;
    let before = (
        git_out(&fixture.root, &["for-each-ref"]),
        git_out(&fixture.root, &["worktree", "list"]),
    );

    let refused = from_request(&daemon, project.id, None).await;

    assert_eq!(
        refused.unwrap_err(),
        Failure::ForkAsks {
            number: 4,
            repository: Some("bob/kaneo".to_owned()),
            author: "bob".to_owned(),
            commit: commit(&head),
        }
    );
    let after = (
        git_out(&fixture.root, &["for-each-ref"]),
        git_out(&fixture.root, &["worktree", "list"]),
    );
    assert_eq!(after, before);
    assert!(!git_ok(&fixture.root, &["cat-file", "-e", &head]));
    assert_eq!(recorded(&daemon).await, 0);
    daemon.close();
}

#[tokio::test]
async fn an_accepted_commit_is_checked_out_and_a_head_that_moved_asks_again() {
    let (fixture, agreed) = kaneo();
    let moved = fixture.push_head("refs/pull/4/head", "later.txt", "later\n");
    request_from(&fixture, Some("bob"), &moved);
    let daemon = open(&fixture);
    let project = add_project(&daemon, &fixture.root).await;

    let asked_again = from_request(&daemon, project.id, Some(&agreed)).await;
    let summary = from_request(&daemon, project.id, Some(&moved))
        .await
        .unwrap();

    assert!(
        matches!(&asked_again, Err(Failure::ForkAsks { commit: asked, .. }) if *asked == commit(&moved)),
        "{asked_again:?}"
    );
    assert_eq!(
        git_out(&fixture.worktree(&summary), &["rev-parse", "HEAD"]),
        moved
    );
    daemon.close();
}

#[tokio::test]
async fn a_parent_that_cant_be_read_asks() {
    let (fixture, head) = kaneo();
    fs::write(fixture.gh.join("parent.fail"), "HTTP 502\n").unwrap();
    request_from(&fixture, Some("usekaneo"), &head);
    let daemon = open(&fixture);
    let project = add_project(&daemon, &fixture.root).await;

    let refused = from_request(&daemon, project.id, None).await;

    assert!(
        matches!(refused, Err(Failure::ForkAsks { .. })),
        "{refused:?}"
    );
    daemon.close();
}

#[tokio::test]
async fn a_deleted_forks_request_asks_and_can_still_be_made() {
    let (fixture, head) = kaneo();
    request_from(&fixture, None, &head);
    let daemon = open(&fixture);
    let project = add_project(&daemon, &fixture.root).await;

    let refused = from_request(&daemon, project.id, None).await;
    let summary = from_request(&daemon, project.id, Some(&head))
        .await
        .unwrap();

    assert!(
        matches!(
            refused,
            Err(Failure::ForkAsks {
                repository: None,
                ..
            })
        ),
        "{refused:?}"
    );
    assert_eq!(
        git_out(&fixture.worktree(&summary), &["rev-parse", "HEAD"]),
        head
    );
    daemon.close();
}

/// Request numbers are read and fetched from origin even when pushes use mine.
#[tokio::test]
async fn a_request_is_fetched_from_origin_when_pushes_use_another_remote() {
    let (fixture, head) = kaneo();
    request_from(&fixture, Some("usekaneo"), &head);
    let mine = fixture.temp.path().join("mine.git");
    git_ok(
        fixture.temp.path(),
        &[
            "clone",
            "--bare",
            fixture.origin.to_str().unwrap(),
            mine.to_str().unwrap(),
        ],
    );
    git_ok(
        &fixture.root,
        &["remote", "add", "mine", mine.to_str().unwrap()],
    );
    fs::create_dir_all(fixture.root.join(".ensemblr")).unwrap();
    fs::write(
        fixture.root.join(".ensemblr/settings.toml"),
        "[git]\nremote_origin = 'mine'\n",
    )
    .unwrap();
    let daemon = open(&fixture);
    let project = add_project(&daemon, &fixture.root).await;
    let summary = from_request(&daemon, project.id, None).await.unwrap();
    assert_eq!(
        git_out(&fixture.root, &["rev-parse", summary.branch.as_str()]),
        head
    );
}

/// A surviving account name cannot authorize a deleted head repository.
#[tokio::test]
async fn a_deleted_head_with_the_signed_in_owner_still_asks() {
    let (fixture, head) = kaneo();
    request_from(&fixture, Some("psoldunov"), &head);
    let path = fixture.gh.join("pr-4.json");
    let mut request: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    request["headRepository"] = serde_json::Value::Null;
    fs::write(path, request.to_string()).unwrap();
    let daemon = open(&fixture);
    let project = add_project(&daemon, &fixture.root).await;
    assert!(matches!(
        from_request(&daemon, project.id, None).await,
        Err(Failure::ForkAsks { .. })
    ));
    assert_eq!(recorded(&daemon).await, 0);
    daemon.close();
}

/// A naming cache must not authorize execution after the account changes.
#[tokio::test]
async fn a_cached_login_cannot_authorize_the_former_accounts_fork() {
    let (fixture, head) = kaneo();
    request_from(&fixture, Some("psoldunov"), &head);
    let daemon = open(&fixture);
    let project = add_project(&daemon, &fixture.root).await;
    from_request(&daemon, project.id, None).await.unwrap();
    let before = recorded(&daemon).await;
    let worktrees = git_out(&fixture.root, &["worktree", "list"]);
    fs::write(fixture.gh.join("login"), "bob\n").unwrap();
    assert!(matches!(
        from_request(&daemon, project.id, None).await,
        Err(Failure::ForkAsks { .. })
    ));
    assert_eq!(recorded(&daemon).await, before);
    fs::remove_file(fixture.gh.join("login")).unwrap();
    assert!(matches!(
        from_request(&daemon, project.id, None).await,
        Err(Failure::ForkAsks { .. })
    ));
    assert_eq!(git_out(&fixture.root, &["worktree", "list"]), worktrees);
    let calls = fs::read_to_string(fixture.gh.join("log")).unwrap();
    assert_eq!(
        calls
            .lines()
            .filter(|line| *line == "api user --hostname github.com --jq .login")
            .count(),
        3
    );
    daemon.close();
}
