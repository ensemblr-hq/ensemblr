//! Continue after a merge (ADR 0156): the Workspace moves onto a numbered
//! successor at the freshly fetched base, leaving its merged branch and
//! pull request behind, across a restart too, its Done card back in In
//! progress; a `-v<n>` marker is bumped, a taken name skipped; uncommitted
//! work and later commits come along; an edit the new base rewrites
//! refuses, and a replay that conflicts keeps the previous base.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses the review helpers it needs"
)]
#[path = "support/review.rs"]
mod review_support;
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_core::{BoardColumn, WorkspaceId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    Failure, ForkedBecause, Notice, Request, Response, ReviewRequest, SourceRequest,
    WorkspaceSummary,
};
use review_support::{PASSING, ask, checks, commit, install, pull_request, summary, workspace};
use support::{Fixture, git, git_ok, git_out};

/// A Workspace with `login.rs` committed, and its worktree.
async fn worked(fixture: &Fixture, daemon: &InProcess) -> (WorkspaceSummary, PathBuf) {
    install(fixture);
    let (summary, worktree) = workspace(daemon, fixture, SourceRequest::DefaultBranch).await;
    commit(&worktree, "login.rs");
    (summary, worktree)
}

/// GitHub squash-merges pull request `number` of `summary`'s branch at
/// its worktree's `HEAD`: `main` gets the worktree's `files` as they are,
/// and the Workspace's first look at it sees it merged.
async fn squashed(
    fixture: &Fixture,
    daemon: &InProcess,
    (summary, worktree): (&WorkspaceSummary, &Path),
    number: u64,
    files: &[&str],
) {
    let branch = summary.branch.as_str();
    let head = git_out(worktree, &["rev-parse", "HEAD"]);
    pull_request(fixture, number, branch, &head, false);
    checks(fixture, number, PASSING, false);
    fs::copy(
        fixture.gh.join(format!("pr-{branch}.merged.json")),
        fixture.gh.join(format!("pr-{branch}.json")),
    )
    .unwrap();
    for file in files {
        fs::copy(worktree.join(file), fixture.seed.join(file)).unwrap();
    }
    fixture.push_main(&format!("Pull request {number}"));
    let workspace = summary.id;
    ask(daemon, ReviewRequest::RefreshPullRequest { workspace })
        .await
        .unwrap();
}

/// `ContinueWorkspace`'s answer.
async fn continued(
    daemon: &InProcess,
    workspace: WorkspaceId,
) -> Result<(WorkspaceSummary, Vec<Notice>), Failure> {
    match daemon
        .request(Request::ContinueWorkspace { workspace })
        .await?
    {
        Response::Workspace { summary, notices } => Ok((summary, notices)),
        other => panic!("ContinueWorkspace answered {other:?}"),
    }
}

/// Origin's `main` as the seed pushed it.
fn main_tip(fixture: &Fixture) -> String {
    git_out(&fixture.seed, &["rev-parse", "HEAD"])
}

#[tokio::test]
async fn a_merged_pull_request_continues_on_a_successor_at_the_fetched_base() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (before, worktree) = worked(&fixture, &daemon).await;
    let head = git_out(&worktree, &["rev-parse", "HEAD"]);
    squashed(&fixture, &daemon, (&before, &worktree), 7, &["login.rs"]).await;
    assert_eq!(summary(&daemon, before.id).await.pr_number, Some(7));
    let done = Request::SetColumn {
        workspace: before.id,
        column: BoardColumn::Done,
        before: None,
    };
    daemon.request(done).await.unwrap();

    let (after, notices) = continued(&daemon, before.id).await.unwrap();

    let successor = format!("{}-v1", before.branch);
    assert_eq!(notices, []);
    assert_eq!(after.branch.as_str(), successor);
    assert_eq!(after.column, BoardColumn::InProgress);
    assert_eq!((after.pr, after.pr_number), (None, None));
    assert_eq!(git_out(&worktree, &["branch", "--show-current"]), successor);
    assert_eq!(
        git_out(&worktree, &["rev-parse", "HEAD"]),
        main_tip(&fixture)
    );
    assert_eq!(
        git_out(&fixture.root, &["rev-parse", before.branch.as_str()]),
        head
    );
    let tracking = format!("branch.{successor}.merge");
    assert!(!git_ok(&fixture.root, &["config", "--get", &tracking]));

    let workspace = before.id;
    ask(&daemon, ReviewRequest::RefreshPullRequest { workspace })
        .await
        .unwrap();
    assert_eq!(summary(&daemon, workspace).await.pr_number, None);
    daemon.close();
    let daemon = fixture.open();
    let reopened = summary(&daemon, workspace).await;
    assert_eq!(reopened.branch.as_str(), successor);
    assert_eq!(reopened.pr_number, None);
}

#[tokio::test]
async fn a_successor_bumps_its_marker_instead_of_stacking_one() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (first, worktree) = worked(&fixture, &daemon).await;
    squashed(&fixture, &daemon, (&first, &worktree), 7, &["login.rs"]).await;
    let (second, _) = continued(&daemon, first.id).await.unwrap();
    commit(&worktree, "signup.rs");
    squashed(&fixture, &daemon, (&second, &worktree), 8, &["signup.rs"]).await;

    let (third, notices) = continued(&daemon, first.id).await.unwrap();

    assert_eq!(notices, []);
    assert_eq!(third.branch.as_str(), format!("{}-v2", first.branch));
    assert_eq!(
        git_out(&worktree, &["rev-parse", "HEAD"]),
        main_tip(&fixture)
    );
}

#[tokio::test]
async fn a_successor_name_a_branch_already_has_is_skipped() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (before, worktree) = worked(&fixture, &daemon).await;
    squashed(&fixture, &daemon, (&before, &worktree), 7, &["login.rs"]).await;
    git(&fixture.root, &["branch", &format!("{}-v1", before.branch)]);

    let (after, _) = continued(&daemon, before.id).await.unwrap();

    assert_eq!(after.branch.as_str(), format!("{}-v2", before.branch));
}

#[tokio::test]
async fn uncommitted_work_carries_over_to_the_successor() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (before, worktree) = worked(&fixture, &daemon).await;
    squashed(&fixture, &daemon, (&before, &worktree), 7, &["login.rs"]).await;
    fs::write(worktree.join("README.md"), "mine\n").unwrap();
    fs::write(worktree.join("notes.txt"), "notes\n").unwrap();

    let (after, notices) = continued(&daemon, before.id).await.unwrap();

    assert_eq!(notices, []);
    assert_eq!(after.branch.as_str(), format!("{}-v1", before.branch));
    assert_eq!(
        git_out(&worktree, &["rev-parse", "HEAD"]),
        main_tip(&fixture)
    );
    let read = |name| fs::read_to_string(worktree.join(name)).unwrap();
    assert_eq!(read("README.md"), "mine\n");
    assert_eq!(read("notes.txt"), "notes\n");
}

#[tokio::test]
async fn a_commit_after_the_merged_head_is_replayed_on_the_base() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (before, worktree) = worked(&fixture, &daemon).await;
    squashed(&fixture, &daemon, (&before, &worktree), 7, &["login.rs"]).await;
    fs::write(worktree.join("later.rs"), "later\n").unwrap();
    git(&worktree, &["add", "later.rs"]);
    let author = "--author=Ada <ada@example.com>";
    git(
        &worktree,
        &["commit", "--quiet", author, "--message", "Later"],
    );

    let (_, notices) = continued(&daemon, before.id).await.unwrap();

    assert_eq!(notices, []);
    assert_eq!(
        git_out(&worktree, &["rev-parse", "HEAD^"]),
        main_tip(&fixture)
    );
    assert_eq!(
        git_out(&worktree, &["log", "-1", "--format=%s|%an <%ae>"]),
        "Later|Ada <ada@example.com>"
    );
    assert_eq!(
        fs::read_to_string(worktree.join("later.rs")).unwrap(),
        "later\n"
    );
    assert_eq!(git_out(&worktree, &["status", "--porcelain"]), "");
}

#[tokio::test]
async fn an_uncommitted_edit_the_new_base_rewrites_refuses_naming_it() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (before, worktree) = worked(&fixture, &daemon).await;
    fs::write(fixture.seed.join("README.md"), "demo, merged\n").unwrap();
    squashed(&fixture, &daemon, (&before, &worktree), 7, &["login.rs"]).await;
    fs::write(worktree.join("README.md"), "mine\n").unwrap();
    let head = git_out(&worktree, &["rev-parse", "HEAD"]);

    let refused = continued(&daemon, before.id).await;

    assert_eq!(
        refused,
        Err(Failure::UncommittedWouldBeOverwritten {
            files: vec![ensemblr_core::RepoPath::parse("README.md").unwrap()],
        })
    );
    let successor = format!("refs/heads/{}-v1", before.branch);
    assert!(!git_ok(
        &fixture.root,
        &["rev-parse", "--verify", &successor]
    ));
    assert_eq!(git_out(&worktree, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        fs::read_to_string(worktree.join("README.md")).unwrap(),
        "mine\n"
    );
    assert_eq!(summary(&daemon, before.id).await.branch, before.branch);
}

#[tokio::test]
async fn a_replay_that_conflicts_forks_from_head_and_says_so() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (before, worktree) = worked(&fixture, &daemon).await;
    fs::write(fixture.seed.join("README.md"), "demo, merged\n").unwrap();
    squashed(&fixture, &daemon, (&before, &worktree), 7, &["login.rs"]).await;
    fs::write(worktree.join("README.md"), "later\n").unwrap();
    git(
        &worktree,
        &["commit", "--quiet", "--all", "--message", "Later"],
    );
    let head = git_out(&worktree, &["rev-parse", "HEAD"]);

    let (after, notices) = continued(&daemon, before.id).await.unwrap();

    assert_eq!(
        notices,
        [Notice::ForkedFromHead {
            reason: ForkedBecause::ReplayConflicted
        }]
    );
    assert_eq!(after.branch.as_str(), format!("{}-v1", before.branch));
    assert_eq!(git_out(&worktree, &["rev-parse", "HEAD"]), head);
    assert_eq!(git_out(&worktree, &["status", "--porcelain"]), "");
}

#[tokio::test]
async fn a_pull_request_that_hasnt_merged_refuses() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (before, worktree) = worked(&fixture, &daemon).await;
    let head = git_out(&worktree, &["rev-parse", "HEAD"]);
    pull_request(&fixture, 7, before.branch.as_str(), &head, false);
    let workspace = before.id;
    ask(&daemon, ReviewRequest::RefreshPullRequest { workspace })
        .await
        .unwrap();

    assert_eq!(continued(&daemon, workspace).await, Err(Failure::NotMerged));
    assert_eq!(summary(&daemon, workspace).await.branch, before.branch);
}
