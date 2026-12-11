//! The close-out after a merge (plan §6 "done when" #2.5 to #2.7): the card
//! to Done, the linked issue closed through `gh` once however many ask,
//! the local base fast-forwarded only where nothing has it checked out,
//! `Blocked` by a dirty root that has it, left alone in another worktree,
//! and archive on merge keeping a branch the Workspace adopted.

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

use std::str::FromStr as _;

use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::{IssueCloseOut, LocalBaseSync, MergeMethod, MergeOutcome};
use ensemblr_core::{BoardColumn, Lifecycle};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{ReviewRequest, ReviewResponse, SourceRequest};
use review_support::{
    PASSING, ask, checks, commit, config_json, install, log, merge_on_github, pull_request, review,
    summary, workspace, write,
};
use support::{Fixture, git, git_ok, git_out};

const NUMBER: u64 = 7;

/// A Workspace from `source`, one commit pushed, pull request 7 open on
/// it and the log knowing it open; then GitHub merges it.
async fn merged_on_github(
    fixture: &Fixture,
    daemon: &InProcess,
    source: SourceRequest,
) -> (ensemblr_core::WorkspaceId, CommitId) {
    install(fixture);
    let (summary, worktree) = workspace(daemon, fixture, source).await;
    let head = commit(&worktree, "login.rs");
    review(
        daemon,
        ReviewRequest::Push {
            workspace: summary.id,
        },
    )
    .await
    .unwrap();
    pull_request(fixture, NUMBER, summary.branch.as_str(), &head, false);
    checks(fixture, NUMBER, PASSING, false);
    ask(
        daemon,
        ReviewRequest::RefreshPullRequest {
            workspace: summary.id,
        },
    )
    .await
    .unwrap();
    merge_on_github(fixture);
    (summary.id, CommitId::from_str(&head).unwrap())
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
    for case in support::gitlab_review::CASES {
        let fixture = Fixture::new();
        let daemon = case.open(&fixture);
        let (workspace, head) =
            merged_on_forge(case, &fixture, &daemon, SourceRequest::DefaultBranch).await;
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
}

#[tokio::test]
async fn a_clean_root_on_the_base_fast_forwards_with_merge_ff_only() {
    for case in support::gitlab_review::CASES {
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
    for case in support::gitlab_review::CASES {
        let fixture = Fixture::new();
        let daemon = case.open(&fixture);
        let (workspace, head) =
            merged_on_forge(case, &fixture, &daemon, SourceRequest::DefaultBranch).await;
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
}

#[tokio::test]
async fn a_base_with_commits_of_its_own_is_never_touched() {
    for case in support::gitlab_review::CASES {
        let fixture = Fixture::new();
        let daemon = case.open(&fixture);
        let (workspace, head) =
            merged_on_forge(case, &fixture, &daemon, SourceRequest::DefaultBranch).await;
        git(&fixture.root, &["checkout", "--quiet", "main"]);
        commit(&fixture.root, "local.txt");
        git(&fixture.root, &["checkout", "--quiet", "work"]);
        let before = git_out(&fixture.root, &["rev-parse", "main"]);

        let base = base_after_merge(&daemon, workspace, head).await;

        assert_eq!(base, LocalBaseSync::Diverged);
        assert_eq!(git_out(&fixture.root, &["rev-parse", "main"]), before);
    }
}

#[tokio::test]
async fn archive_on_merge_archives_and_keeps_an_adopted_branch() {
    for case in support::gitlab_review::CASES {
        let fixture = Fixture::new();
        config_json(
            &fixture,
            r#"{"app":{"git":{"archiveAfterMerge":true,"deleteLocalBranchOnArchive":true}},"repositoryDefaults":{"updateBaseAfterMerge":false}}"#,
        );
        let daemon = case.open(&fixture);
        let source = SourceRequest::Branch {
            name: "feature".to_owned(),
            duplicate: false,
        };
        let (workspace, head) = merged_on_forge(case, &fixture, &daemon, source).await;

        let merged = review(&daemon, merge(workspace, head)).await;

        assert_eq!(
            merged,
            Ok(ReviewResponse::Merged {
                outcome: MergeOutcome::Merged {
                    number: NUMBER,
                    issue: IssueCloseOut::NoLinkedIssue,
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
}

/// Opens and records the request on `case`, pushes a remote base update, and returns its Workspace and head.
async fn merged_on_forge(
    case: support::gitlab_review::Case,
    fixture: &Fixture,
    daemon: &InProcess,
    source: SourceRequest,
) -> (ensemblr_core::WorkspaceId, CommitId) {
    let (created, worktree) = workspace(daemon, fixture, source).await;
    let head = commit(&worktree, "login.rs");
    review(
        daemon,
        ReviewRequest::Push {
            workspace: created.id,
        },
    )
    .await
    .unwrap();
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
    if case != support::gitlab_review::Case::Github {
        case.request(fixture, created.branch.as_str(), &head, false, true);
    }
    (created.id, CommitId::from_str(&head).unwrap())
}
