//! The review actions an agent does (plan §2.7): the prompt goes to the
//! chat the app picked, composed with the co-author trailer when it is on;
//! with no chat, a new Session opens, under the id the app named if it
//! named one, the Review action's on the review model and named "Review";
//! another Workspace's Session is refused. On the fake Harness.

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

use std::time::{Duration, Instant};

use ensemblr_core::followup::Disposition;
use ensemblr_core::review::prompts::{CO_AUTHOR_TRAILER, PromptAction};
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_daemon::Config;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    Failure, NewSession, Request, Response, ReviewRequest, ReviewResponse, SourceRequest,
};
use review_support::{config_json, events, install, review, workspace};
use support::Fixture;

fn open(fixture: &Fixture) -> InProcess {
    InProcess::open(Config {
        fake: Some(support::sessions::fake(1000.0)),
        ..fixture.config()
    })
    .unwrap()
}

async fn session(daemon: &InProcess, workspace: WorkspaceId) -> SessionId {
    let new = NewSession {
        prompt_id: None,
        id: None,
        workspace,
        model: Some("fake/hello".to_owned()),
        thinking: None,
        prompt: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    };
    match daemon.request(Request::StartSession(new)).await {
        Ok(Response::SessionStarted { summary }) => summary.id,
        other => panic!("StartSession answered {other:?}"),
    }
}

/// The first prompt `session` was sent, once it is in its timeline.
async fn prompt(daemon: &InProcess, session: SessionId) -> String {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let read = Request::ReadTimeline {
            session,
            before: None,
            after: None,
            limit: 100,
        };
        if let Ok(Response::Timeline { page }) = daemon.request(read).await
            && let Some(text) = page.entries.iter().find_map(|entry| match &entry.kind {
                EntryKind::UserPrompt { text, .. } => Some(text.clone()),
                _ => None,
            })
        {
            return text;
        }
        assert!(Instant::now() < deadline, "no prompt reached the Session");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn an_action_goes_to_the_chat_asked_for_with_the_co_author_trailer() {
    let fixture = Fixture::new();
    let daemon = open(&fixture);
    install(&fixture);
    let (summary, _) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    let chat = session(&daemon, summary.id).await;

    let sent = review(
        &daemon,
        ReviewRequest::SendAction {
            workspace: summary.id,
            session: Some(chat),
            new_id: None,
            action: PromptAction::CommitAndPush,
        },
    )
    .await;

    assert_eq!(
        sent,
        Ok(ReviewResponse::ActionSent {
            session: chat,
            disposition: Disposition::Start
        })
    );
    let text = prompt(&daemon, chat).await;
    let branch = summary.branch.as_str();
    assert!(
        text.contains(&format!("git push --set-upstream origin HEAD:{branch}")),
        "{text}"
    );
    assert!(text.ends_with(CO_AUTHOR_TRAILER), "{text}");
}

#[tokio::test]
async fn with_no_chat_the_review_opens_its_own_session_named_review() {
    let fixture = Fixture::new();
    config_json(
        &fixture,
        r#"{"app":{"models":{"defaultModel":"fake/hello","reviewModel":"fake/hello"},"git":{"coAuthorEnsemblr":false}}}"#,
    );
    let daemon = open(&fixture);
    install(&fixture);
    let (summary, _) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;

    let sent = review(
        &daemon,
        ReviewRequest::SendAction {
            workspace: summary.id,
            session: None,
            new_id: None,
            action: PromptAction::Review,
        },
    )
    .await;

    let Ok(ReviewResponse::ActionSent { session, .. }) = sent else {
        panic!("SendAction answered {sent:?}");
    };
    let text = prompt(&daemon, session).await;
    assert!(text.contains("its own review skill"), "{text}");
    assert!(!text.contains("Co-authored-by"), "{text}");
    assert_eq!(events(&fixture, r#""name":"Review""#), 1);
}

#[tokio::test]
async fn with_no_chat_the_new_session_takes_the_id_the_app_named() {
    let fixture = Fixture::new();
    config_json(
        &fixture,
        r#"{"app":{"models":{"defaultModel":"fake/hello"}}}"#,
    );
    let daemon = open(&fixture);
    install(&fixture);
    let (summary, _) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    let named: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();

    let sent = review(
        &daemon,
        ReviewRequest::SendAction {
            workspace: summary.id,
            session: None,
            new_id: Some(named),
            action: PromptAction::CommitAndPush,
        },
    )
    .await;

    let Ok(ReviewResponse::ActionSent { session, .. }) = sent else {
        panic!("SendAction answered {sent:?}");
    };
    assert_eq!(session, named);
    assert!(prompt(&daemon, named).await.contains("git push"));
}

#[tokio::test]
async fn a_session_of_another_workspace_is_refused() {
    let fixture = Fixture::new();
    let daemon = open(&fixture);
    install(&fixture);
    let (one, _) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    let (two, _) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    let theirs = session(&daemon, two.id).await;

    let sent = review(
        &daemon,
        ReviewRequest::SendAction {
            workspace: one.id,
            session: Some(theirs),
            new_id: None,
            action: PromptAction::FixErrors {
                failing: Vec::new(),
            },
        },
    )
    .await;

    assert_eq!(sent, Err(Failure::UnknownSession { session: theirs }));
}

/// Keeps Create PR on the Workspace's fork when GitHub CLI is rate limited.
#[tokio::test]
async fn create_pr_uses_the_remote_repository_when_lookup_fails() {
    let fixture = Fixture::new();
    let daemon = open(&fixture);
    install(&fixture);
    let (summary, _) = workspace(&daemon, &fixture, SourceRequest::DefaultBranch).await;
    let chat = session(&daemon, summary.id).await;
    support::git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/contributor/demo.git",
        ],
    );
    review_support::write(
        &fixture,
        "more",
        "#!/bin/sh\necho 'API rate limit exceeded' >&2\nexit 1\n",
    );

    let sent = review(
        &daemon,
        ReviewRequest::SendAction {
            workspace: summary.id,
            session: Some(chat),
            new_id: None,
            action: PromptAction::CreatePr {
                draft: false,
                title: String::new(),
                body: String::new(),
            },
        },
    )
    .await;

    assert!(
        matches!(sent, Ok(ReviewResponse::ActionSent { .. })),
        "{sent:?}"
    );
    let text = prompt(&daemon, chat).await;
    assert!(
        text.contains("`gh pr create") && text.contains("--repo contributor/demo`"),
        "{text}"
    );
}
