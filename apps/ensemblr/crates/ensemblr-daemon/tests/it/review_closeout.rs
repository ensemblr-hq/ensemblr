//! The close-out after a merge (plan §6 "done when" #2.5 to #2.7): the card
//! to Done, the linked issue closed through `gh` once however many ask,
//! the local base fast-forwarded only where nothing has it checked out,
//! `Blocked` by a dirty root that has it, left alone in another worktree,
//! and archive on merge keeping a branch the Workspace adopted.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::gitlab_review;
use std::str::FromStr as _;

use crate::support::review::{
    ask, commit, config_json, install, log, merge_on_github, pushed, review, summary, write,
};
use crate::support::{Fixture, git, git_ok, git_out};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::closing::ClosingIssues;
use ensemblr_core::review::merge::{IssueCloseOut, LocalBaseSync, MergeMethod, MergeOutcome};
use ensemblr_core::{BoardColumn, Lifecycle};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{ReviewRequest, ReviewResponse, SourceRequest};

const NUMBER: u64 = 7;

/// A Workspace from `source`, one commit pushed, pull request 7 open on
/// it and the log knowing it open; then GitHub merges it. Returns the
/// Workspace and the pushed head.
async fn merged_on_github(
    fixture: &Fixture,
    daemon: &InProcess,
    source: SourceRequest,
) -> (ensemblr_core::WorkspaceId, CommitId) {
    install(fixture);
    merged_on_forge(gitlab_review::Case::Github, fixture, daemon, source).await
}

fn merge(workspace: ensemblr_core::WorkspaceId, head: CommitId) -> ReviewRequest {
    ReviewRequest::MergePullRequest {
        workspace,
        method: MergeMethod::Squash,
        override_checks: false,
        expected_head: head,
    }
}

async fn base_after_merge(
    daemon: &InProcess,
    workspace: ensemblr_core::WorkspaceId,
    head: CommitId,
) -> LocalBaseSync {
    match review(daemon, merge(workspace, head)).await {
        Ok(ReviewResponse::Merged {
            outcome: MergeOutcome::Merged { base, .. },
        }) => base,
        other => panic!("the merge answered {other:?}"),
    }
}

#[tokio::test]
async fn a_merge_closes_out_the_card_the_issue_and_the_base_once() {
    let fixture = Fixture::new();
    fixture.issue(5, "Fix the login");
    let daemon = fixture.open();
    let (workspace, head) = merged_on_github(
        &fixture,
        &daemon,
        SourceRequest::Issue {
            repo: None,
            number: 5,
            assigned_ok: false,
            id: None,
        },
    )
    .await;

    let (one, two, seen) = tokio::join!(
        review(&daemon, merge(workspace, head)),
        review(&daemon, merge(workspace, head)),
        ask(&daemon, ReviewRequest::RefreshPullRequest { workspace }),
    );

    for outcome in [one, two] {
        assert_eq!(
            outcome,
            Ok(ReviewResponse::Merged {
                outcome: MergeOutcome::Merged {
                    number: NUMBER,
                    issue: IssueCloseOut::Closed,
                    unconnected: None,
                    further: ClosingIssues::default(),
                    base: LocalBaseSync::FastForwarded,
                    archived: false,
                }
            })
        );
    }
    seen.unwrap();
    let calls = log(&fixture);
    assert_eq!(
        calls
            .matches("issue close 5 --repo octocat/demo --reason completed")
            .count(),
        1,
        "{calls}"
    );
    assert_eq!(summary(&daemon, workspace).await.column, BoardColumn::Done);
    assert_eq!(
        git_out(&fixture.root, &["rev-parse", "refs/heads/main"]),
        git_out(&fixture.seed, &["rev-parse", "HEAD"])
    );
}

#[tokio::test]
async fn an_issue_done_already_is_left_alone() {
    let fixture = Fixture::new();
    fixture.issue(5, "Fix the login");
    let daemon = fixture.open();
    let (workspace, head) = merged_on_github(
        &fixture,
        &daemon,
        SourceRequest::Issue {
            repo: None,
            number: 5,
            assigned_ok: false,
            id: None,
        },
    )
    .await;
    write(
        &fixture,
        "issue-octocat-demo-5.json",
        r#"{"number":5,"title":"Fix the login","url":"https://github.com/octocat/demo/issues/5","state":"CLOSED"}"#,
    );

    let merged = review(&daemon, merge(workspace, head)).await;

    assert!(
        matches!(
            merged,
            Ok(ReviewResponse::Merged {
                outcome: MergeOutcome::Merged {
                    issue: IssueCloseOut::AlreadyDone,
                    unconnected: None,
                    ..
                }
            })
        ),
        "{merged:?}"
    );
    assert!(!log(&fixture).contains("issue close"));
}

#[tokio::test]
async fn a_dirty_root_on_the_base_blocks_the_fast_forward() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, head) = merged_on_github(&fixture, &daemon, SourceRequest::DefaultBranch).await;
    git(&fixture.root, &["checkout", "--quiet", "main"]);
    std::fs::write(fixture.root.join("README.md"), "mine\n").unwrap();
    let before = git_out(&fixture.root, &["rev-parse", "main"]);

    let base = base_after_merge(&daemon, workspace, head).await;

    assert!(
        matches!(base, LocalBaseSync::Blocked { detail: Some(_) }),
        "{base:?}"
    );
    assert_eq!(git_out(&fixture.root, &["rev-parse", "main"]), before);
}

#[tokio::test]
async fn a_clean_root_on_the_base_fast_forwards_with_merge_ff_only() {
    for case in gitlab_review::CASES {
        let fixture = Fixture::new();
        let daemon = case.open(&fixture);
        let (workspace, head) =
            merged_on_forge(case, &fixture, &daemon, SourceRequest::DefaultBranch).await;
        git(&fixture.root, &["checkout", "--quiet", "main"]);

        let base = base_after_merge(&daemon, workspace, head).await;

        assert_eq!(base, LocalBaseSync::FastForwarded);
        assert_eq!(
            std::fs::read_to_string(fixture.root.join("README.md")).unwrap(),
            "demo, merged\n"
        );
    }
}

#[tokio::test]
async fn a_base_checked_out_in_another_worktree_is_left_alone() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, head) = merged_on_github(&fixture, &daemon, SourceRequest::DefaultBranch).await;
    let other = fixture.temp.path().join("other");
    git(
        &fixture.root,
        &[
            "worktree",
            "add",
            "--quiet",
            other.to_str().unwrap(),
            "main",
        ],
    );
    let before = git_out(&fixture.root, &["rev-parse", "main"]);

    let base = base_after_merge(&daemon, workspace, head).await;

    assert_eq!(base, LocalBaseSync::CheckedOutElsewhere);
    assert_eq!(git_out(&fixture.root, &["rev-parse", "main"]), before);
}

#[tokio::test]
async fn a_base_with_commits_of_its_own_is_never_touched() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, head) = merged_on_github(&fixture, &daemon, SourceRequest::DefaultBranch).await;
    git(&fixture.root, &["checkout", "--quiet", "main"]);
    commit(&fixture.root, "local.txt");
    git(&fixture.root, &["checkout", "--quiet", "work"]);
    let before = git_out(&fixture.root, &["rev-parse", "main"]);

    let base = base_after_merge(&daemon, workspace, head).await;

    assert_eq!(base, LocalBaseSync::Diverged);
    assert_eq!(git_out(&fixture.root, &["rev-parse", "main"]), before);
}

#[tokio::test]
async fn archive_on_merge_archives_and_keeps_an_adopted_branch() {
    let fixture = Fixture::new();
    config_json(
        &fixture,
        r#"{"app":{"git":{"archiveAfterMerge":true,"deleteLocalBranchOnArchive":true}},"repositoryDefaults":{"updateBaseAfterMerge":false}}"#,
    );
    let daemon = fixture.open();
    let source = SourceRequest::Branch {
        name: "feature".to_owned(),
        duplicate: false,
    };
    let (workspace, head) = merged_on_github(&fixture, &daemon, source).await;

    let merged = review(&daemon, merge(workspace, head)).await;

    assert_eq!(
        merged,
        Ok(ReviewResponse::Merged {
            outcome: MergeOutcome::Merged {
                number: NUMBER,
                issue: IssueCloseOut::NoLinkedIssue,
                unconnected: None,
                further: ClosingIssues::default(),
                base: LocalBaseSync::Disabled,
                archived: true,
            }
        })
    );
    assert_eq!(
        summary(&daemon, workspace).await.lifecycle,
        Lifecycle::Archived
    );
    assert!(git_ok(
        &fixture.root,
        &["rev-parse", "--verify", "refs/heads/feature"]
    ));
}

/// Opens and records the request on `case`'s forge for a Workspace cut from
/// `source`, then merges a base update on the remote. Returns the Workspace
/// and the pushed head.
async fn merged_on_forge(
    case: gitlab_review::Case,
    fixture: &Fixture,
    daemon: &InProcess,
    source: SourceRequest,
) -> (ensemblr_core::WorkspaceId, CommitId) {
    let (created, head) = pushed(fixture, daemon, source).await;
    case.request(fixture, created.branch.as_str(), &head, false, false);
    ask(
        daemon,
        ReviewRequest::RefreshPullRequest {
            workspace: created.id,
        },
    )
    .await
    .unwrap();
    merge_on_github(fixture);
    (created.id, CommitId::from_str(&head).unwrap())
}
