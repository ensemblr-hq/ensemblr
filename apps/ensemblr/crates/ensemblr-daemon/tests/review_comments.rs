//! Review comments and todos through requests (plan §2.4, §6 "done when"
//! #3): a thread written, replied to, resolved, reopened and deleted; what
//! is refused; Add all to chat capped at ten; and everything surviving a
//! restart, positions coming back through the search when the file
//! changed while the daemon was down. The anchors come from Builder A's
//! texts.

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

use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::{CommentId, TodoId};
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    DocumentSelection, Failure, NewComment, Response, ReviewFailure, ReviewRequest, ReviewResponse,
    SourceRequest,
};
use review_support::{ask, events, review, workspace};
use support::Fixture;

/// Ten lines, the fifth `let answer = 42;`.
const LIB: &str = "fn one() {}\nfn two() {}\n\nfn main() {\n    let answer = 42;\n    println!(\"{answer}\");\n}\n\nfn three() {}\nfn four() {}\n";

fn new(path: &str, line: Option<u32>, body: &str) -> NewComment {
    NewComment {
        path: RepoPath::parse(path).unwrap(),
        line,
        side: Side::New,
        body: body.to_owned(),
    }
}

async fn add(
    daemon: &InProcess,
    workspace: WorkspaceId,
    comments: Vec<NewComment>,
) -> Result<Vec<CommentId>, Failure> {
    match review(
        daemon,
        ReviewRequest::AddComments {
            workspace,
            comments,
        },
    )
    .await?
    {
        ReviewResponse::CommentsAdded { comments } => Ok(comments),
        other => panic!("AddComments answered {other:?}"),
    }
}

async fn documents(
    daemon: &InProcess,
    workspace: WorkspaceId,
    selection: DocumentSelection,
) -> (Vec<String>, Option<u32>) {
    match review(
        daemon,
        ReviewRequest::RenderDocuments {
            workspace,
            selection,
        },
    )
    .await
    {
        Ok(ReviewResponse::Documents { documents, capped }) => (
            documents
                .into_iter()
                .map(|document| document.markdown)
                .collect(),
            capped,
        ),
        other => panic!("RenderDocuments answered {other:?}"),
    }
}

async fn world() -> (Fixture, InProcess, WorkspaceId, std::path::PathBuf) {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let (summary, worktree) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    fs::write(worktree.join("lib.rs"), LIB).unwrap();
    (fixture, daemon, summary.id, worktree)
}

#[tokio::test]
async fn a_thread_is_written_replied_to_resolved_reopened_and_deleted() {
    let (fixture, daemon, workspace, _) = world().await;

    let ids = add(
        &daemon,
        workspace,
        vec![
            new("lib.rs", Some(4), "Why 42?"),
            new("lib.rs", None, "Split this file."),
        ],
    )
    .await
    .unwrap();
    let Ok(ReviewResponse::Replied { .. }) = review(
        &daemon,
        ReviewRequest::ReplyToComment {
            workspace,
            comment: ids[0],
            body: "It is the answer.".to_owned(),
        },
    )
    .await
    else {
        panic!("no reply");
    };
    let resolve = |comments: Vec<CommentId>, resolved| ReviewRequest::SetResolved {
        workspace,
        comments,
        resolved,
    };

    assert_eq!(
        review(&daemon, resolve(vec![ids[0], ids[0]], true)).await,
        Ok(ReviewResponse::Resolved {
            changed: vec![ids[0]],
            not_found: Vec::new()
        })
    );
    assert_eq!(
        review(&daemon, resolve(vec![ids[0]], true)).await,
        Ok(ReviewResponse::Resolved {
            changed: Vec::new(),
            not_found: vec![ids[0]]
        }),
        "already as asked"
    );
    let (thread, _) = documents(
        &daemon,
        workspace,
        DocumentSelection::Comments {
            comments: vec![ids[0]],
        },
    )
    .await;
    assert!(
        thread[0].starts_with("# Review comment on `lib.rs:5`"),
        "{}",
        thread[0]
    );
    assert!(thread[0].contains("let answer = 42;"), "{}", thread[0]);
    assert!(thread[0].contains("resolved by the user"), "{}", thread[0]);
    assert!(thread[0].contains("It is the answer."), "{}", thread[0]);

    assert_eq!(
        review(&daemon, resolve(vec![ids[0], ids[1]], false)).await,
        Ok(ReviewResponse::Resolved {
            changed: vec![ids[0]],
            not_found: vec![ids[1]]
        })
    );
    assert_eq!(
        ask(
            &daemon,
            ReviewRequest::DeleteComment {
                workspace,
                comment: ids[1]
            }
        )
        .await,
        Ok(Response::Done)
    );
    let (unresolved, capped) =
        documents(&daemon, workspace, DocumentSelection::AllUnresolved).await;
    assert_eq!((unresolved.len(), capped), (1, None));
    assert_eq!(events(&fixture, "comment_added"), 2);
    assert_eq!(events(&fixture, "comment_reopened"), 1);
    assert_eq!(events(&fixture, "comment_deleted"), 1);
}

#[tokio::test]
async fn what_doesnt_fit_is_refused_with_its_code() {
    let (_fixture, daemon, workspace, _) = world().await;
    let refused = |failure| Err(Failure::Review(failure));

    assert_eq!(
        add(&daemon, workspace, vec![new("lib.rs", None, "  ")]).await,
        refused(ReviewFailure::EmptyBody)
    );
    assert_eq!(
        add(
            &daemon,
            workspace,
            vec![new("lib.rs", None, &"x".repeat(4001))]
        )
        .await,
        refused(ReviewFailure::BodyTooLong { max: 4000 })
    );
    let many = (0..51).map(|_| new("lib.rs", None, "x")).collect();
    assert_eq!(
        add(&daemon, workspace, many).await,
        refused(ReviewFailure::TooManyComments { max: 50 })
    );
    assert_eq!(
        add(
            &daemon,
            workspace,
            vec![new("lib.rs", Some(10), "past the end")]
        )
        .await,
        refused(ReviewFailure::LineOutOfRange {
            line: 10,
            lines: 10
        })
    );
    assert!(matches!(
        add(&daemon, workspace, vec![new("gone.rs", None, "x")]).await,
        Err(Failure::Review(ReviewFailure::NotAFile { .. }))
    ));
    let ghost = CommentId::from_uuid(uuid::Uuid::now_v7());
    assert_eq!(
        review(
            &daemon,
            ReviewRequest::ReplyToComment {
                workspace,
                comment: ghost,
                body: "x".to_owned()
            }
        )
        .await,
        Err(Failure::Review(ReviewFailure::UnknownComment {
            comment: ghost
        }))
    );
    // Nothing above was written.
    assert!(
        add(&daemon, workspace, vec![new("lib.rs", Some(0), "fine")])
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn add_all_to_chat_takes_ten_unresolved_threads_and_says_it_capped() {
    let (_fixture, daemon, workspace, _) = world().await;
    let comments = (0..12)
        .map(|n| new("lib.rs", Some(n % 10), &format!("comment {n}")))
        .collect();
    let ids = add(&daemon, workspace, comments).await.unwrap();
    review(
        &daemon,
        ReviewRequest::SetResolved {
            workspace,
            comments: vec![ids[0]],
            resolved: true,
        },
    )
    .await
    .unwrap();

    let (all, capped) = documents(&daemon, workspace, DocumentSelection::AllUnresolved).await;

    assert_eq!(all.len(), 10);
    assert_eq!(capped, Some(11));
    assert!(
        all[0].contains("comment 1"),
        "oldest unresolved first: {}",
        all[0]
    );
}

#[tokio::test]
async fn todos_are_added_ticked_and_removed() {
    let (fixture, daemon, workspace, _) = world().await;
    let Ok(ReviewResponse::TodoAdded { todo }) = review(
        &daemon,
        ReviewRequest::AddTodo {
            workspace,
            text: "Write the changelog".to_owned(),
        },
    )
    .await
    else {
        panic!("no todo");
    };

    assert_eq!(
        ask(
            &daemon,
            ReviewRequest::SetTodoDone {
                workspace,
                todo,
                done: true
            }
        )
        .await,
        Ok(Response::Done)
    );
    assert_eq!(
        ask(&daemon, ReviewRequest::RemoveTodo { workspace, todo }).await,
        Ok(Response::Done)
    );
    let ghost = TodoId::from_uuid(uuid::Uuid::now_v7());
    assert_eq!(
        ask(
            &daemon,
            ReviewRequest::RemoveTodo {
                workspace,
                todo: ghost
            }
        )
        .await,
        Err(Failure::Review(ReviewFailure::UnknownTodo { todo: ghost }))
    );
    assert_eq!(
        ask(
            &daemon,
            ReviewRequest::AddTodo {
                workspace,
                text: "x".repeat(501)
            }
        )
        .await,
        Err(Failure::Review(ReviewFailure::BodyTooLong { max: 500 }))
    );
    assert_eq!(events(&fixture, "todo_toggled"), 1);
}

#[tokio::test]
async fn the_review_survives_a_restart_and_positions_come_back_through_the_search() {
    let (fixture, daemon, workspace, worktree) = world().await;
    let ids = add(
        &daemon,
        workspace,
        vec![
            new("lib.rs", Some(4), "Why 42?"),
            new("lib.rs", Some(9), "Gone soon."),
        ],
    )
    .await
    .unwrap();
    review(
        &daemon,
        ReviewRequest::ReplyToComment {
            workspace,
            comment: ids[0],
            body: "Because.".to_owned(),
        },
    )
    .await
    .unwrap();
    review(
        &daemon,
        ReviewRequest::SetResolved {
            workspace,
            comments: vec![ids[1]],
            resolved: true,
        },
    )
    .await
    .unwrap();
    review(
        &daemon,
        ReviewRequest::AddTodo {
            workspace,
            text: "Ship it".to_owned(),
        },
    )
    .await
    .unwrap();
    let path = RepoPath::parse("lib.rs").unwrap();
    ask(
        &daemon,
        ReviewRequest::SetViewed {
            workspace,
            path,
            viewed: true,
        },
    )
    .await
    .unwrap();
    daemon.close();
    // While it is down, three lines go in above the comment's.
    fs::write(worktree.join("lib.rs"), format!("// a\n// b\n// c\n{LIB}")).unwrap();

    let daemon = fixture.open();
    let (thread, _) = documents(
        &daemon,
        workspace,
        DocumentSelection::Comments {
            comments: ids.clone(),
        },
    )
    .await;

    assert!(
        thread[0].starts_with("# Review comment on `lib.rs:8`"),
        "{}",
        thread[0]
    );
    assert!(thread[0].contains("Because."));
    assert!(thread[1].contains("resolved by the user"), "{}", thread[1]);
    assert_eq!(events(&fixture, "todo_added"), 1);
    assert_eq!(events(&fixture, "file_viewed"), 1);
}
