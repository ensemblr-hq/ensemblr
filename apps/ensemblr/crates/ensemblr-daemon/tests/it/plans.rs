//! A planning Session's plan (phase 11, Builder B): Claude Code's
//! `ExitPlanMode` submits it, the daemon saves it under `.context/plans/`
//! and puts it in front of the user, the composer locks, and Approve,
//! Refine and Hand off decide it.
//!
//! The submission comes from part A's gate (`Gate::SubmitPlan`); step 0's
//! stub refuses every call while planning, so these wait for part A.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support;
use std::fs;
use std::path::PathBuf;

use crate::support::modes::{PLAN, PLANNING, REVISED, fake_with, notices, open, submit, text};
use crate::support::sessions::{Follow, World, eventually};
use ensemblr_client::{AgentFailure, ClientError, Failure, PlanAnswer, SessionState};
use ensemblr_core::SessionId;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::plan::{PlanDecision, PlanState};
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};

/// A turn that submits [`PLAN`], one that submits [`REVISED`], one that
/// implements it.
fn scripts() -> Vec<(&'static str, String)> {
    let end = r#"{"step":"end"}"#;
    vec![(
        "planner",
        [
            text("Here is the plan."),
            submit(PLAN),
            text("Never said: the turn ends with the plan."),
            end.to_owned(),
            text("Revising."),
            submit(REVISED),
            end.to_owned(),
            text("Implementing."),
        ]
        .join("\n"),
    )]
}

/// A world on the planner scripts, with a journal.
async fn world() -> (World, FakeJournal) {
    let journal = FakeJournal::default();
    let fake = FakeConfig {
        journal: Some(journal.clone()),
        ..fake_with(50.0, &scripts())
    };
    (World::new(fake, None).await, journal)
}

/// Opens a planner that submits its plan, followed until the plan waits.
async fn submitted(world: &World) -> (SessionId, Follow) {
    let session = open(world, "planner", "Plan the receipts", PLANNING)
        .await
        .id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.state == SessionState::AwaitingPlanReview)
        .await;
    (session, follow)
}

/// The text of each turn `session` was sent.
fn sent(journal: &FakeJournal, session: SessionId) -> Vec<String> {
    journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Send { session: to, text } if to.to_string() == session.to_string() => {
                Some(text)
            }
            _ => None,
        })
        .collect()
}

/// [`sent`], once `session` was sent `count` turns.
async fn sent_once(journal: &FakeJournal, session: SessionId, count: usize) -> Vec<String> {
    eventually(async || Some(sent(journal, session)).filter(|turns| turns.len() >= count)).await
}

/// Follows until the turn Approve started has run: its answer follows the
/// decision, and nothing runs.
async fn implemented(follow: &mut Follow) {
    follow
        .until(|view| {
            view.entries
                .iter()
                .skip_while(|entry| {
                    entry.kind
                        != EntryKind::PlanDecided {
                            decision: PlanDecision::Approved,
                        }
                })
                .any(|entry| matches!(entry.kind, EntryKind::Text { .. }))
                && support::sessions::ended(view.summary.state)
        })
        .await;
}

/// The plan's file in `world`'s only Workspace.
fn plan_file(world: &World, path: &str) -> PathBuf {
    let folder = world.fixture.places.workspaces().join("demo");
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path().join(path))
        .find(|file| file.exists())
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn plan_submission_writes_the_file_and_locks_the_composer() {
    let (world, _) = world().await;

    let (session, follow) = submitted(&world).await;

    let plan = follow.view.detail.plan.clone().unwrap();
    assert_eq!(
        (plan.title.as_str(), plan.revision),
        ("Sort the receipts", 1)
    );
    assert_eq!(plan.state, PlanState::Pending);
    assert!(
        plan.path.starts_with(".context/plans/") && plan.path.ends_with("-sort-the-receipts.md")
    );
    let file = fs::read_to_string(plan_file(&world, &plan.path)).unwrap();
    assert!(
        file.starts_with("---\ntitle: \"Sort the receipts\"\n"),
        "{file}"
    );
    assert!(
        file.contains(&format!("agentSessionId: {session}\n"))
            && file.ends_with(&format!("{PLAN}\n"))
    );
    let entries = &follow.view.entries;
    assert!(entries.iter().any(|entry| entry.kind
        == EntryKind::Plan {
            title: "Sort the receipts".to_owned(),
            path: plan.path.clone(),
            revision: 1,
            markdown: PLAN.to_owned(),
        }));
    assert_eq!(notices(entries), [SessionNotice::PlanSubmitted]);
    assert!(
        !entries
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Failure { .. }))
    );
    let locked = world.client.send_message(session, "more").await;
    assert!(
        matches!(
            locked,
            Err(ClientError::Daemon(Failure::Agent(
                AgentFailure::PlanReviewPending { .. }
            )))
        ),
        "{locked:?}"
    );
    let (read, markdown) = world.client.read_plan(session).await.unwrap();
    assert_eq!((read, markdown.as_str()), (plan, PLAN));
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_queued_while_planning_waits_for_the_plans_answer() {
    let (world, journal) = world().await;
    let session = open(&world, "planner", "Plan the receipts", PLANNING)
        .await
        .id;
    world
        .client
        .send(session, Message::text("and the invoices"), SendHow::Queue)
        .await
        .unwrap();
    let mut follow = world.follow(session).await;

    follow
        .until(|view| view.summary.state == SessionState::AwaitingPlanReview)
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    assert_eq!(
        sent(&journal, session).len(),
        1,
        "only the planning turn ran"
    );
    assert_eq!(
        world.client.read_plan(session).await.unwrap().0.state,
        PlanState::Pending
    );

    // Plan Mode off dismisses the plan, and the queue starts its message.
    world
        .client
        .set_session_modes(session, ModeChange::Plan(false))
        .await
        .unwrap();
    assert!(sent_once(&journal, session, 2).await[1].contains("and the invoices"));
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn approve_refine_hand_off() {
    let (world, journal) = world().await;
    let client = &world.client;

    let (refining, mut refine) = submitted(&world).await;
    client
        .answer_plan(refining, PlanAnswer::Refine)
        .await
        .unwrap();
    refine
        .until(|view| view.summary.state == SessionState::Idle)
        .await;
    assert_eq!(
        refine.view.detail.plan.as_ref().unwrap().state,
        PlanState::Refining
    );
    assert_eq!(
        refine.view.summary.modes, PLANNING,
        "refining keeps planning"
    );

    let (approved, mut approve) = submitted(&world).await;
    let opened = client
        .answer_plan(approved, PlanAnswer::Approve { message: None })
        .await
        .unwrap();
    implemented(&mut approve).await;
    assert!(opened.is_none());
    assert_eq!(approve.view.summary.modes, SessionModes::OFF);
    assert_eq!(sent(&journal, approved).len(), 2);
    assert_eq!(
        support::sessions::prompts(&approve.view.entries).len(),
        1,
        "the turn Approve starts shows its decision, not an empty prompt"
    );

    let (handing, mut hand) = submitted(&world).await;
    let to = client
        .answer_plan(handing, PlanAnswer::HandOff { model: None })
        .await
        .unwrap()
        .unwrap();
    let handed_off = EntryKind::PlanDecided {
        decision: PlanDecision::HandedOff { to: to.id },
    };
    hand.until(|view| view.entries.iter().any(|entry| entry.kind == handed_off))
        .await;
    assert_eq!(to.modes, SessionModes::OFF);
    let path = hand.view.detail.plan.clone().unwrap().path;
    let first = sent_once(&journal, to.id, 1).await.remove(0);
    assert!(
        first.contains(&format!("<attached_file path=\"{path}\" kind=\"file\"")),
        "{first}"
    );
    assert!(first.ends_with("Implement the attached plan"), "{first}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_approves_own_turn_is_told_to_implement_the_plan() {
    let (world, journal) = world().await;
    let session = open(&world, "planner", "Plan the receipts", PLANNING)
        .await
        .id;
    world
        .client
        .send(session, Message::text("and the invoices"), SendHow::Queue)
        .await
        .unwrap();
    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.state == SessionState::AwaitingPlanReview)
        .await;
    let path = follow.view.detail.plan.clone().unwrap().path;

    world
        .client
        .answer_plan(
            session,
            PlanAnswer::Approve {
                message: Some(Message::text("start with the parser")),
            },
        )
        .await
        .unwrap();
    let turns = sent_once(&journal, session, 3).await;

    let approved = format!("approved the plan in `{path}`");
    let told: Vec<&String> = turns
        .iter()
        .filter(|text| text.contains(&approved))
        .collect();
    assert_eq!(told.len(), 1, "{turns:#?}");
    assert!(told[0].contains("start with the parser"), "{}", told[0]);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_doesnt_tell_an_implemented_plan_again() {
    let (mut world, journal) = world().await;
    let (session, mut follow) = submitted(&world).await;
    world
        .client
        .answer_plan(session, PlanAnswer::Approve { message: None })
        .await
        .unwrap();
    implemented(&mut follow).await;

    world.restart(None).await;
    world
        .client
        .send_message(session, "and the tests")
        .await
        .unwrap();
    let turns = sent_once(&journal, session, 3).await;
    assert!(turns[1].contains("approved the plan"), "{}", turns[1]);
    assert!(!turns[2].contains("approved the plan"), "{}", turns[2]);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_to_a_revision_no_longer_waiting_is_refused() {
    let (world, _) = world().await;
    let (session, _) = submitted(&world).await;

    let stale = world
        .client
        .answer_revision(session, Some(2), PlanAnswer::Refine)
        .await;
    let shown = world
        .client
        .answer_revision(session, Some(1), PlanAnswer::Refine)
        .await;

    assert!(
        matches!(
            stale,
            Err(ClientError::Daemon(Failure::Agent(
                AgentFailure::NoPendingPlan { .. }
            )))
        ),
        "{stale:?}"
    );
    assert!(shown.is_ok(), "{shown:?}");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn plan_mode_off_while_refining_dismisses_the_plan() {
    let (world, _) = world().await;
    let (session, mut follow) = submitted(&world).await;
    world
        .client
        .answer_plan(session, PlanAnswer::Refine)
        .await
        .unwrap();

    world
        .client
        .set_session_modes(session, ModeChange::Plan(false))
        .await
        .unwrap();
    follow
        .until(|view| {
            view.detail
                .plan
                .as_ref()
                .is_some_and(|plan| plan.state == PlanState::Dismissed)
                && view.entries.iter().any(|entry| {
                    entry.kind
                        == EntryKind::PlanDecided {
                            decision: PlanDecision::Dismissed,
                        }
                })
        })
        .await;

    assert_eq!(follow.view.summary.modes, SessionModes::OFF);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_plan_shows_after_restarts_and_a_reopen_but_closed_wins() {
    let (mut world, _) = world().await;
    let (session, _) = submitted(&world).await;

    let harness_restarted = world.client.restart_harness(session).await.unwrap().state;
    world.restart(None).await;
    let restarted = world.follow(session).await.view.summary.state;
    world.client.close_session(session).await.unwrap();
    world.restart(None).await;
    let closed = world.follow(session).await.view.summary.state;
    let reopened = world.client.reopen_session(session).await.unwrap().state;

    assert_eq!(
        (harness_restarted, restarted, closed, reopened),
        (
            SessionState::AwaitingPlanReview,
            SessionState::AwaitingPlanReview,
            SessionState::Closed,
            SessionState::AwaitingPlanReview
        )
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refinement_rewrites_the_same_file() {
    let (world, _) = world().await;
    let (session, mut follow) = submitted(&world).await;
    let first = follow.view.detail.plan.clone().unwrap();

    world
        .client
        .answer_plan(session, PlanAnswer::Refine)
        .await
        .unwrap();
    world
        .client
        .send_message(session, "Group them by month")
        .await
        .unwrap();
    let plans = |view: &ensemblr_client::SessionView| {
        view.entries
            .iter()
            .filter(|entry| matches!(entry.kind, EntryKind::Plan { .. }))
            .count()
    };
    follow
        .until(|view| {
            plans(view) == 2
                && view
                    .detail
                    .plan
                    .as_ref()
                    .is_some_and(|plan| plan.revision == 2 && plan.state == PlanState::Pending)
        })
        .await;

    let second = follow.view.detail.plan.clone().unwrap();
    assert_eq!(second.path, first.path);
    let file = fs::read_to_string(plan_file(&world, &second.path)).unwrap();
    assert!(
        file.contains("revision: 2\n") && file.ends_with(&format!("{REVISED}\n")),
        "{file}"
    );
    world.shutdown().await;
}
