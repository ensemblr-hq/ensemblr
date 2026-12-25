//! AFK (phase 11, Builder B; Ensemblr 0.2 ADR 0060): only what Approval
//! required would ask about is approved; a write outside the Workspace and
//! a question are refused with what to do instead, so nothing waits on an
//! absent user.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

#[allow(dead_code, reason = "each test binary uses a different part of it")]
mod modes_support;

use std::cell::Cell;

use ensemblr_client::SessionState;
use ensemblr_core::modes::ModeChange;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::{PermissionMode, RefuseReason};
use ensemblr_core::timeline::{EntryKind, QuestionItem};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};
use modes_support::{AWAY, fake_with, open, ran, refused, text};
use serde_json::json;
use support::sessions::{Follow, World, fake};

/// Follows `session` to the end of its turn, and says whether it ever
/// waited for the user.
async fn waited(world: &World, session: ensemblr_core::SessionId) -> (Follow, bool) {
    let mut follow = world.follow(session).await;
    let asked = Cell::new(false);
    follow
        .until(|view| {
            let waits = matches!(
                view.summary.state,
                SessionState::AwaitingApproval | SessionState::AwaitingAnswer
            );
            asked.set(asked.get() || waits);
            support::sessions::ended(view.summary.state)
        })
        .await;
    (follow, asked.get())
}

#[tokio::test(flavor = "multi_thread")]
async fn afk_auto_approves_approval_required_and_refuses_outside_writes() {
    let world = World::new(fake(50.0), None).await;

    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ApprovalRequired))
        .await
        .unwrap();
    let inside = open(&world, "ask-edit-inside", "Edit it", AWAY).await.id;
    let (approved, asked_inside) = waited(&world, inside).await;
    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::WorkspaceTrusted))
        .await
        .unwrap();
    let outside = open(&world, "ask-edit-outside", "Edit /etc", AWAY).await.id;
    let (refusal, asked_outside) = waited(&world, outside).await;

    assert!(
        !asked_inside && !asked_outside,
        "nothing waited for the user"
    );
    assert!(ran(&approved.view.entries), "{:#?}", approved.view.entries);
    assert_eq!(refused(&approved.view.entries), []);
    assert_eq!(
        refused(&refusal.view.entries),
        [("Edit", RefuseReason::Afk)]
    );
    assert!(!ran(&refusal.view.entries));
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn afk_saves_claude_codes_memory_without_asking() {
    let world = World::new(fake(50.0), None).await;

    let session = open(&world, "ask-remember", "Remember it", AWAY).await.id;
    let (saved, asked) = waited(&world, session).await;

    assert!(!asked, "nothing waited for the user");
    assert_eq!(refused(&saved.view.entries), []);
    assert!(ran(&saved.view.entries), "{:#?}", saved.view.entries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_while_afk_is_refused_and_never_waits() {
    let question = json!({
        "step": "tool", "name": "AskUserQuestion", "result": "ok",
        "input": {"questions": [{
            "question": "Which parser?", "header": "Parser", "multiSelect": false,
            "options": [{"label": "pest", "description": ""}, {"label": "nom", "description": ""}],
        }]},
        "permission": {"wait_ms": 30_000_000, "on_timeout": "deny"},
    });
    let world = World::new(
        fake_with(
            50.0,
            &[("ask", format!("{question}\n{}", text("Picked one.")))],
        ),
        None,
    )
    .await;

    let session = open(&world, "ask", "Pick a parser", AWAY).await.id;
    let (follow, asked) = waited(&world, session).await;

    assert!(!asked, "the Session never waited for an answer");
    assert_eq!(
        refused(&follow.view.entries),
        [("AskUserQuestion", RefuseReason::Afk)]
    );
    assert_eq!(follow.view.detail.questions.len(), 0);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_questions_previews_reach_the_app_and_not_the_history() {
    let question = json!({
        "step": "tool", "name": "AskUserQuestion", "result": "ok",
        "input": {"questions": [{
            "question": "Which layout?", "header": "Layout", "multiSelect": false,
            "options": [
                {"label": "Rows", "description": "", "preview": "+---+"},
                {"label": "Cards", "description": ""},
            ],
        }]},
        "permission": {"wait_ms": 30_000_000, "on_timeout": "deny"},
    });
    let world = World::new(
        fake_with(
            50.0,
            &[("ask", format!("{question}\n{}", text("Picked one.")))],
        ),
        None,
    )
    .await;

    let session = open(&world, "ask", "Pick a layout", SessionModes::default())
        .await
        .id;
    let mut follow = world.follow(session).await;
    follow.until(|view| !view.detail.questions.is_empty()).await;

    let previews = |questions: &[QuestionItem]| -> Vec<Option<String>> {
        questions
            .iter()
            .flat_map(|question| &question.options)
            .map(|option| option.preview.clone())
            .collect()
    };
    assert_eq!(
        previews(&follow.view.detail.questions[0].questions),
        [Some("+---+".to_owned()), None]
    );
    let kept = follow
        .view
        .entries
        .iter()
        .find_map(|entry| match &entry.kind {
            EntryKind::QuestionAsked { questions, .. } => Some(questions.as_slice()),
            _ => None,
        })
        .expect("the history records the Question");
    assert_eq!(previews(kept), [None, None]);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn afk_switched_on_mid_turn_is_steered_into_the_turn_that_runs() {
    let journal = FakeJournal::default();
    let config = FakeConfig {
        journal: Some(journal.clone()),
        ..fake(50.0)
    };
    let world = World::new(config, None).await;
    let steers = || -> Vec<String> {
        journal
            .calls()
            .into_iter()
            .filter_map(|call| match call {
                FakeCall::Steer { text, .. } => Some(text),
                _ => None,
            })
            .collect()
    };
    let idle = world.open("hello", "hi").await.id;
    world.follow(idle).await.until_idle().await;
    let working = world.open("long", "work").await.id;
    world
        .follow(working)
        .await
        .until(|view| view.summary.state == SessionState::Running)
        .await;

    for (session, change) in [
        (idle, ModeChange::Afk(true)),
        (working, ModeChange::Afk(true)),
        (working, ModeChange::Afk(false)),
    ] {
        world
            .client
            .set_session_modes(session, change)
            .await
            .unwrap();
    }

    let steered = steers();
    assert_eq!(
        steered.len(),
        1,
        "only the switch on, into a running turn: {steered:?}"
    );
    assert!(steered[0].starts_with("<ensemblr-context>"), "{steered:?}");
    assert!(steered[0].contains("AFK is on"), "{steered:?}");
    assert!(steered[0].contains("delivery loop"), "{steered:?}");
    world.shutdown().await;
}

#[path = "afk/pull_request.rs"]
mod pull_request;
