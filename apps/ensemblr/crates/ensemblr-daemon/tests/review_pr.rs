//! The pull request through the fake `gh` (plan §6 "done when" #2): push,
//! the link and state recorded once, the pill, pending checks, the preview's
//! blockers, the override, the head guard, Mark ready, a merge queue, the
//! compare page, GitHub's threads as documents, and a remote off GitHub.

#[allow(
    dead_code,
    reason = "each test binary uses the review helpers it needs"
)]
#[path = "support/review.rs"]
mod review_support;

#[allow(
    dead_code,
    reason = "each review test binary uses different fixture operations"
)]
#[path = "support/gitlab_review.rs"]
mod gitlab_review;
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::str::FromStr as _;

use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::{Blocker, MergeMethod, MergeOutcome};
use ensemblr_core::review::pr::{PrPill, PrState};
use ensemblr_protocol::{
    DocumentSelection, Failure, PushRejection, Request, Response, ReviewFailure, ReviewGh,
    ReviewRequest, ReviewResponse, SourceRequest,
};
use review_support::{
    FAILING, PASSING, ask, checks, commit, config_json, events, install, log, pull_request, review,
    summary, workspace, write,
};
use support::{Fixture, git, git_out};

const NUMBER: u64 = 7;

/// A Workspace with one commit, pushed, and pull request 7 open on it.
async fn opened(
    fixture: &Fixture,
    daemon: &ensemblr_daemon::testing::InProcess,
    draft: bool,
) -> (ensemblr_core::WorkspaceId, String, std::path::PathBuf) {
    install(fixture);
    let (summary, worktree) = workspace(daemon, fixture, SourceRequest::DefaultBranch).await;
    let head = commit(&worktree, "login.rs");
    let pushed = review(
        daemon,
        ReviewRequest::Push {
            workspace: summary.id,
        },
    )
    .await;
    assert_eq!(pushed, Ok(ReviewResponse::Pushed { set_upstream: true }));
    pull_request(fixture, NUMBER, summary.branch.as_str(), &head, draft);
    checks(fixture, NUMBER, PASSING, false);
    (summary.id, head, worktree)
}

#[tokio::test]
async fn a_push_sets_the_upstream_once_then_has_nothing_to_push() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    install(&fixture);
    let (summary, worktree) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    let head = commit(&worktree, "login.rs");

    let first = review(
        &daemon,
        ReviewRequest::Push {
            workspace: summary.id,
        },
    )
    .await;
    let second = review(
        &daemon,
        ReviewRequest::Push {
            workspace: summary.id,
        },
    )
    .await;

    assert_eq!(first, Ok(ReviewResponse::Pushed { set_upstream: true }));
    let pushed = git_out(&fixture.origin, &["rev-parse", summary.branch.as_str()]);
    assert_eq!(pushed, head);
    assert_eq!(second, Err(Failure::Review(ReviewFailure::NothingToPush)));
    commit(&worktree, "more.rs");
    assert_eq!(
        review(
            &daemon,
            ReviewRequest::Push {
                workspace: summary.id
            }
        )
        .await,
        Ok(ReviewResponse::Pushed {
            set_upstream: false
        })
    );
}

#[tokio::test]
async fn without_set_upstream_on_push_a_new_branch_has_no_upstream_and_a_rejection_is_named() {
    let fixture = Fixture::new();
    config_json(&fixture, r#"{"app":{"git":{"setUpstreamOnPush":false}}}"#);
    let daemon = fixture.open();
    install(&fixture);
    let (summary, worktree) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    commit(&worktree, "login.rs");

    assert_eq!(
        review(
            &daemon,
            ReviewRequest::Push {
                workspace: summary.id
            }
        )
        .await,
        Err(Failure::Review(ReviewFailure::NoUpstream))
    );

    // Someone else pushed the branch first: the remote has commits it hasn't.
    git(&fixture.seed, &["fetch", "--quiet", "origin"]);
    git(
        &fixture.seed,
        &[
            "checkout",
            "--quiet",
            "-b",
            summary.branch.as_str(),
            "origin/main",
        ],
    );
    commit(&fixture.seed, "theirs.rs");
    git(
        &fixture.seed,
        &["push", "--quiet", "origin", summary.branch.as_str()],
    );
    git(&worktree, &["fetch", "--quiet", "origin"]);
    let branch = summary.branch.as_str();
    git(
        &worktree,
        &[
            "branch",
            "--quiet",
            "--set-upstream-to",
            &format!("origin/{branch}"),
        ],
    );
    assert_eq!(
        review(
            &daemon,
            ReviewRequest::Push {
                workspace: summary.id
            }
        )
        .await,
        Err(Failure::Review(ReviewFailure::PushRejected {
            reason: PushRejection::NonFastForward
        }))
    );
}

#[tokio::test]
async fn a_pull_request_found_is_linked_and_its_state_recorded_once() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, _, _) = opened(&fixture, &daemon, false).await;

    for _ in 0..3 {
        let refreshed = ask(&daemon, ReviewRequest::RefreshPullRequest { workspace }).await;
        assert_eq!(refreshed, Ok(Response::Done));
    }

    assert_eq!(summary(&daemon, workspace).await.pr, Some(PrPill::Ready));
    assert_eq!(events(&fixture, "pull_request_linked"), 1);
    assert_eq!(events(&fixture, "pull_request_state_changed"), 1);
    let calls = log(&fixture);
    assert!(calls.contains("pr view "), "{calls}");
    assert!(
        calls.contains("--repo github.com/octocat/demo --json number,url,state"),
        "{calls}"
    );
    assert!(
        calls.contains("pr checks 7 --repo github.com/octocat/demo --json name,state,bucket"),
        "{calls}"
    );
}

#[tokio::test]
async fn pending_checks_are_no_failure_and_show_as_checking() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, _, _) = opened(&fixture, &daemon, false).await;
    checks(&fixture, NUMBER, FAILING, true);

    ask(&daemon, ReviewRequest::RefreshPullRequest { workspace })
        .await
        .unwrap();
    assert_eq!(summary(&daemon, workspace).await.pr, Some(PrPill::Failing));

    checks(
        &fixture,
        NUMBER,
        r#"[{"name":"test","bucket":"pending","state":"QUEUED"}]"#,
        true,
    );
    ask(&daemon, ReviewRequest::RefreshPullRequest { workspace })
        .await
        .unwrap();
    assert_eq!(summary(&daemon, workspace).await.pr, Some(PrPill::Checking));
}

#[tokio::test]
async fn a_draft_is_marked_ready_first_and_failing_checks_need_the_override() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, head, _) = opened(&fixture, &daemon, true).await;
    checks(&fixture, NUMBER, FAILING, true);
    let expected_head = CommitId::from_str(&head).unwrap();
    let merge = |override_checks| ReviewRequest::MergePullRequest {
        workspace,
        method: MergeMethod::Squash,
        override_checks,
        expected_head,
    };

    let Ok(ReviewResponse::MergePreview { preview }) =
        review(&daemon, ReviewRequest::PreviewMerge { workspace }).await
    else {
        panic!("no preview");
    };
    assert_eq!(preview.state, PrState::Draft);
    assert_eq!(
        preview.blockers,
        [
            Blocker::Draft,
            Blocker::ChecksFailing {
                names: vec!["lint".to_owned()]
            },
            Blocker::ChecksPending { count: 1 },
        ]
    );
    assert_eq!(preview.head, expected_head);
    assert_eq!(preview.methods, [MergeMethod::Squash, MergeMethod::Merge]);
    assert_eq!(
        review(&daemon, merge(true)).await,
        Err(Failure::Review(ReviewFailure::PullRequestIsDraft))
    );

    assert_eq!(
        ask(&daemon, ReviewRequest::MarkReady { workspace }).await,
        Ok(Response::Done)
    );
    assert_eq!(
        review(&daemon, merge(false)).await,
        Err(Failure::Review(ReviewFailure::ChecksBlockMerge {
            failing: vec!["lint".to_owned()],
            pending: 1,
        }))
    );
    assert!(!log(&fixture).contains("pr merge"), "nothing was merged");

    let merged = review(&daemon, merge(true)).await;
    assert!(
        matches!(
            merged,
            Ok(ReviewResponse::Merged {
                outcome: MergeOutcome::Merged { number: NUMBER, .. }
            })
        ),
        "{merged:?}"
    );
    let calls = log(&fixture);
    assert!(
        calls.contains(&format!("pr ready {NUMBER} --repo github.com/octocat/demo")),
        "{calls}"
    );
    assert!(
        calls.contains(&format!("--squash --match-head-commit {head} --admin")),
        "{calls}"
    );
}

#[tokio::test]
async fn a_head_moved_since_the_preview_merges_nothing() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, _, _) = opened(&fixture, &daemon, false).await;
    let stale = CommitId::from_bytes([9; 20]);

    let merged = review(
        &daemon,
        ReviewRequest::MergePullRequest {
            workspace,
            method: MergeMethod::Squash,
            override_checks: false,
            expected_head: stale,
        },
    )
    .await;

    assert!(
        matches!(
            merged,
            Err(Failure::Review(ReviewFailure::HeadMoved { expected, .. })) if expected == stale
        ),
        "{merged:?}"
    );
    assert!(!log(&fixture).contains("pr merge"));
}

#[tokio::test]
async fn a_merge_queue_answers_queued_and_a_refusal_is_a_code() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, head, _) = opened(&fixture, &daemon, false).await;
    let merge = ReviewRequest::MergePullRequest {
        workspace,
        method: MergeMethod::Squash,
        override_checks: false,
        expected_head: CommitId::from_str(&head).unwrap(),
    };
    write(
        &fixture,
        "merge-7.refused",
        "GraphQL: Repository rule violations found\n\nChanges must be made through a pull request with a required review.",
    );

    assert!(matches!(
        review(&daemon, merge.clone()).await,
        Err(Failure::Review(ReviewFailure::MergeRefused { .. }))
    ));

    std::fs::remove_file(fixture.gh.join("merge-7.refused")).unwrap();
    write(&fixture, "merge-7.queued", "");
    assert_eq!(
        review(&daemon, merge).await,
        Ok(ReviewResponse::Merged {
            outcome: MergeOutcome::Queued { number: NUMBER }
        })
    );
}

#[tokio::test]
async fn create_pr_manually_opens_githubs_compare_page() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    install(&fixture);
    let (summary, _) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;

    let url = review(
        &daemon,
        ReviewRequest::CompareUrl {
            workspace: summary.id,
        },
    )
    .await;

    assert_eq!(
        url,
        Ok(ReviewResponse::Url {
            url: format!(
                "https://github.com/octocat/demo/compare/main...{}?expand=1",
                summary.branch
            )
        })
    );
}

#[tokio::test]
async fn githubs_threads_render_as_documents_and_add_all_takes_the_unresolved() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, _, _) = opened(&fixture, &daemon, false).await;
    write(
        &fixture,
        "threads-7.json",
        r#"{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[{"isResolved":false,"isOutdated":false,"path":"login.rs","line":1,"originalLine":1,"diffSide":"RIGHT","comments":{"nodes":[{"author":{"login":"hubot"},"body":"Rename this.","url":"https://github.com/octocat/demo/pull/7#discussion_r1","createdAt":"2026-10-20T09:12:44Z"}]}},{"isResolved":true,"isOutdated":false,"path":"login.rs","line":1,"originalLine":1,"diffSide":"RIGHT","comments":{"nodes":[{"author":{"login":"hubot"},"body":"Done.","url":"https://github.com/octocat/demo/pull/7#discussion_r2","createdAt":"2026-10-20T09:12:44Z"}]}}],"pageInfo":{"hasNextPage":false,"endCursor":null}}}}}}"#,
    );
    ask(&daemon, ReviewRequest::RefreshPullRequest { workspace })
        .await
        .unwrap();

    let render = |selection| ReviewRequest::RenderDocuments {
        workspace,
        selection,
    };
    let Ok(ReviewResponse::Documents { documents, capped }) = review(
        &daemon,
        render(DocumentSelection::Github {
            urls: vec!["https://github.com/octocat/demo/pull/7#discussion_r2".to_owned()],
        }),
    )
    .await
    else {
        panic!("no documents");
    };
    assert_eq!((documents.len(), capped), (1, None));
    assert!(documents[0].markdown.contains("resolved on GitHub"));

    let Ok(ReviewResponse::Documents { documents, .. }) =
        review(&daemon, render(DocumentSelection::AllUnresolved)).await
    else {
        panic!("no documents");
    };
    assert_eq!(documents.len(), 1);
    assert!(documents[0].markdown.contains("Rename this."));
    assert!(log(&fixture).contains("api graphql --hostname github.com --paginate"));
}

/// An unchanged remote with no forge reuses its Workspace's negative lookup.
#[tokio::test]
async fn a_remote_off_github_says_so_and_fails_nothing() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    install(&fixture);
    std::fs::remove_file(fixture.gh.join("repo.json")).unwrap();
    let (summary, _) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;

    let refreshed = ask(
        &daemon,
        ReviewRequest::RefreshPullRequest {
            workspace: summary.id,
        },
    )
    .await;

    assert_eq!(refreshed, Err(Failure::Review(ReviewFailure::NotGithub)));
    assert_eq!(summary.pr, None);
    ask(
        &daemon,
        ReviewRequest::RefreshPullRequest {
            workspace: summary.id,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(log(&fixture).matches("repo view").count(), 1);
}

/// `SetBase`'s answer: the Workspace's Base branch after it.
async fn set_base(
    daemon: &ensemblr_daemon::testing::InProcess,
    workspace: ensemblr_core::WorkspaceId,
    base: &str,
) -> Result<Option<String>, Failure> {
    let request = Request::SetBase {
        workspace,
        base: base.to_owned(),
    };
    match daemon.request(request).await? {
        Response::Workspace { summary, .. } => {
            Ok(summary.base.map(|base| base.as_str().to_owned()))
        }
        other => panic!("SetBase answered {other:?}"),
    }
}

#[tokio::test]
async fn a_new_base_retargets_the_open_pull_request_by_its_bare_name() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, _, _) = opened(&fixture, &daemon, false).await;
    let refreshed = ask(&daemon, ReviewRequest::RefreshPullRequest { workspace }).await;
    assert_eq!(refreshed, Ok(Response::Done));

    let moved = set_base(&daemon, workspace, "origin/feature").await;

    assert_eq!(moved, Ok(Some("origin/feature".to_owned())));
    let calls = log(&fixture);
    assert!(
        calls.contains(&format!(
            "pr edit {NUMBER} --repo github.com/octocat/demo --base feature"
        )),
        "{calls}"
    );
}

#[tokio::test]
async fn a_retarget_github_refuses_leaves_the_base_as_it_was() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (workspace, _, _) = opened(&fixture, &daemon, false).await;
    let refreshed = ask(&daemon, ReviewRequest::RefreshPullRequest { workspace }).await;
    assert_eq!(refreshed, Ok(Response::Done));
    write(
        &fixture,
        &format!("edit-{NUMBER}.fail"),
        "GraphQL: Proposed base branch was not found (updatePullRequest)",
    );
    let before = summary(&daemon, workspace).await.base;

    let refused = set_base(&daemon, workspace, "feature").await;

    assert_eq!(
        refused,
        Err(Failure::Review(ReviewFailure::Gh {
            command: ReviewGh::PrEdit,
            status: Some(1),
        }))
    );
    assert_eq!(summary(&daemon, workspace).await.base, before);
    assert_eq!(events(&fixture, "base_changed"), 0);
}

#[tokio::test]
async fn both_forges_link_once_and_reject_a_stale_merge_head() {
    use gitlab_review::CASES;
    for case in CASES {
        let fixture = Fixture::new();
        let daemon = case.open(&fixture);
        let (created, worktree) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
        let head = commit(&worktree, "login.rs");
        review(
            &daemon,
            ReviewRequest::Push {
                workspace: created.id,
            },
        )
        .await
        .unwrap();
        case.request(&fixture, created.branch.as_str(), &head, false, false);
        for _ in 0..2 {
            ask(
                &daemon,
                ReviewRequest::RefreshPullRequest {
                    workspace: created.id,
                },
            )
            .await
            .unwrap();
        }
        assert_eq!(
            summary(&daemon, created.id).await.pr,
            Some(PrPill::Ready),
            "{case:?}"
        );
        assert_eq!(events(&fixture, "pull_request_linked"), 1, "{case:?}");
        let stale = CommitId::from_bytes([9; 20]);
        let answer = review(
            &daemon,
            ReviewRequest::MergePullRequest {
                workspace: created.id,
                method: MergeMethod::Squash,
                override_checks: false,
                expected_head: stale,
            },
        )
        .await;
        assert!(
            matches!(answer, Err(Failure::Review(ReviewFailure::HeadMoved { expected, .. })) if expected == stale),
            "{case:?}: {answer:?}"
        );
        assert!(!case.merge_called(&fixture), "{case:?}");
    }
}

#[tokio::test]
async fn both_forges_keep_drafts_unmergeable_and_retarget_by_bare_branch() {
    use gitlab_review::CASES;
    for case in CASES {
        let fixture = Fixture::new();
        let daemon = case.open(&fixture);
        let (created, worktree) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
        let head = commit(&worktree, "login.rs");
        review(
            &daemon,
            ReviewRequest::Push {
                workspace: created.id,
            },
        )
        .await
        .unwrap();
        case.request(&fixture, created.branch.as_str(), &head, true, false);
        let workspace = created.id;
        let Ok(ReviewResponse::MergePreview { preview }) =
            review(&daemon, ReviewRequest::PreviewMerge { workspace }).await
        else {
            panic!("{case:?}: no preview")
        };
        assert_eq!(preview.state, PrState::Draft, "{case:?}");
        assert!(preview.blockers.contains(&Blocker::Draft), "{case:?}");
        let refused = review(
            &daemon,
            ReviewRequest::MergePullRequest {
                workspace,
                method: MergeMethod::Squash,
                override_checks: false,
                expected_head: CommitId::from_str(&head).unwrap(),
            },
        )
        .await;
        assert_eq!(
            refused,
            Err(Failure::Review(ReviewFailure::PullRequestIsDraft)),
            "{case:?}"
        );
        assert!(!case.merge_called(&fixture));
        assert_eq!(
            set_base(&daemon, workspace, "origin/feature").await,
            Ok(Some("origin/feature".to_owned())),
            "{case:?}"
        );
        let calls = case.log(&fixture);
        if case == gitlab_review::Case::Github {
            assert!(calls.contains("--base feature"), "{calls}");
        } else {
            assert!(!preview.override_available);
            assert!(preview.merge_policy.is_some());
            assert!(calls.contains("target_branch=feature"), "{calls}");
            let (host, _) = case.address();
            assert!(calls.contains(&format!("--hostname {host}")), "{calls}");
        }
    }
}

#[tokio::test]
async fn gitlab_jobs_and_unresolved_discussions_reach_the_review() {
    use gitlab_review::Case;
    use serde_json::json;
    for case in [Case::Gitlab, Case::SelfManaged, Case::OldServer] {
        let fixture = Fixture::new();
        let daemon = case.open(&fixture);
        let (created, worktree) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
        let head = commit(&worktree, "login.rs");
        review(
            &daemon,
            ReviewRequest::Push {
                workspace: created.id,
            },
        )
        .await
        .unwrap();
        case.request(&fixture, created.branch.as_str(), &head, false, false);
        case.api(&fixture, "GET", "projects/42/merge_requests/7/discussions", &json!([
            {"id":"unresolved","notes":[{"id":11,"system":false,"resolvable":true,"resolved":false,"body":"Rename this.","author":{"username":"reviewer"},"created_at":"2026-10-20T09:12:44Z","position":{"new_path":"login.rs","new_line":1,"head_sha":head}}]},
            {"id":"resolved","notes":[{"id":12,"system":false,"resolvable":true,"resolved":true,"body":"Done.","author":{"username":"reviewer"},"created_at":"2026-10-20T09:12:44Z","position":{"old_path":"login.rs","old_line":1,"head_sha":head}}]},
            {"id":"system","notes":[{"id":13,"system":true,"body":"changed title"}]}
        ]));
        let workspace = created.id;
        for (status, allowed, expected) in [
            ("failed", false, PrPill::Failing),
            ("running", false, PrPill::Checking),
            ("failed", true, PrPill::Ready),
            ("manual", false, PrPill::Ready),
        ] {
            case.api(&fixture, "GET", "projects/42/pipelines/99/jobs", &json!([{"id":1,"name":"test","stage":"test","status":status,"allow_failure":allowed,"web_url":"https://ci/test"}]));
            ask(&daemon, ReviewRequest::RefreshPullRequest { workspace })
                .await
                .unwrap();
            assert_eq!(
                summary(&daemon, workspace).await.pr,
                Some(expected),
                "{case:?}: {status}, allow_failure={allowed}"
            );
        }
        let answer = review(
            &daemon,
            ReviewRequest::RenderDocuments {
                workspace,
                selection: DocumentSelection::AllUnresolved,
            },
        )
        .await
        .unwrap();
        let ReviewResponse::Documents { documents, .. } = answer else {
            panic!("{case:?}: no documents")
        };
        assert_eq!(documents.len(), 1, "{case:?}");
        assert!(documents[0].markdown.contains("Rename this."));
        assert!(!documents[0].markdown.contains("changed title"));
    }
}

#[tokio::test]
async fn gitlab_merge_trains_report_queued_and_pin_the_previewed_head() {
    use gitlab_review::Case;
    use serde_json::json;
    let case = Case::SelfManaged;
    let fixture = Fixture::new();
    let daemon = case.open(&fixture);
    let project = json!({"id":42,"path_with_namespace":"a/b/c","web_url":"https://git.example.test/a/b/c","merge_method":"merge","squash_option":"default_on","issues_enabled":true,"only_allow_merge_if_pipeline_succeeds":false,"merge_trains_enabled":true});
    for path in ["projects/a%2Fb%2Fc", "projects/42"] {
        case.api(&fixture, "GET", path, &project);
    }
    let (created, worktree) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    let head = commit(&worktree, "login.rs");
    review(
        &daemon,
        ReviewRequest::Push {
            workspace: created.id,
        },
    )
    .await
    .unwrap();
    case.request(&fixture, created.branch.as_str(), &head, false, false);
    case.api(
        &fixture,
        "PUT",
        "projects/42/merge_requests/7/merge",
        &case.snapshot(created.branch.as_str(), &head, false, false),
    );
    let merged = review(
        &daemon,
        ReviewRequest::MergePullRequest {
            workspace: created.id,
            method: MergeMethod::Squash,
            override_checks: false,
            expected_head: CommitId::from_str(&head).unwrap(),
        },
    )
    .await;
    assert_eq!(
        merged,
        Ok(ReviewResponse::Merged {
            outcome: MergeOutcome::Queued { number: 7 }
        })
    );
    let calls = case.log(&fixture);
    assert!(calls.contains(&format!("sha={head}")), "{calls}");
    assert!(calls.contains("auto_merge=false"), "{calls}");
    let after_merge = calls.split("--method PUT").last().unwrap();
    assert!(
        after_merge
            .lines()
            .any(|line| line.contains("--method GET") && line.contains("merge_requests")),
        "the opened response must be followed by a read: {calls}"
    );
    assert!(!calls.contains("should_remove_source_branch"), "{calls}");
}

/// Repeated pipeline statuses appear once and optional pipelines never block a merge.
#[tokio::test]
async fn gitlab_commit_statuses_are_deduplicated_and_follow_pipeline_policy() {
    use gitlab_review::Case;
    use serde_json::json;
    let case = Case::SelfManaged;
    let fixture = Fixture::new();
    let daemon = case.open(&fixture);
    let (created, worktree) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    let head = commit(&worktree, "login.rs");
    review(
        &daemon,
        ReviewRequest::Push {
            workspace: created.id,
        },
    )
    .await
    .unwrap();
    case.request(&fixture, created.branch.as_str(), &head, false, false);
    let job = json!({"id":1,"name":"unit","status":"failed","allow_failure":false});
    case.api(
        &fixture,
        "GET",
        "projects/42/pipelines/99/jobs",
        &json!([job]),
    );
    case.api(
        &fixture,
        "GET",
        &format!("projects/42/repository/commits/{head}/statuses"),
        &json!([job, {"id":2,"name":"external","status":"failed"}]),
    );
    for required in [false, true] {
        case.api(
            &fixture,
            "GET",
            "projects/42",
            &json!({"only_allow_merge_if_pipeline_succeeds":required}),
        );
        let ReviewResponse::MergePreview { preview } = review(
            &daemon,
            ReviewRequest::PreviewMerge {
                workspace: created.id,
            },
        )
        .await
        .unwrap() else {
            panic!("no preview");
        };
        assert_eq!(preview.checks.len(), 2);
        assert_eq!(
            preview
                .checks
                .iter()
                .map(|check| check.required)
                .collect::<Vec<_>>(),
            [Some(required), Some(required)]
        );
        assert_eq!(
            preview
                .blockers
                .iter()
                .any(|blocker| matches!(blocker, Blocker::ChecksFailing { .. })),
            required
        );
    }
}
