//! A planning message the Harness can't plan: who holds it, and where the
//! user reads why.

use std::sync::Arc;

use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_fake_harness::FakeJournal;
use ensemblr_protocol::{AgentFailure, Failure, Response, SessionState};

use super::{Fixture, sends, session, session_with_script, wait_for_actor};
use crate::hub::sessions::SessionFeed;
use crate::sessions::actor::Command;
use crate::sessions::{followup, open, timeline};
use crate::shared::Shared;

/// Plan Mode alone.
const PLAN: SessionModes = SessionModes {
    plan: true,
    ..SessionModes::OFF
};

/// A Session that plans, its plan tool disconnected, with "plan this" held in
/// its queue under the id returned.
async fn holding() -> (Fixture, Arc<SessionFeed>, FakeJournal, PromptId) {
    let (fixture, feed, journal) =
        session_with_script(r#"{"step":"pause","ms":60000}"#, PLAN).await;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    followup::push(
        &fixture.shared,
        feed.id(),
        &Message::text("plan this"),
        Some(id),
    )
    .unwrap();
    followup::publish(&fixture.shared, &feed);
    journal.disconnect_plan_tool(true);
    (fixture, feed, journal, id)
}

/// How often `feed`'s timeline says a message wasn't sent for want of the
/// plan tool.
async fn said(shared: &Arc<Shared>, feed: &SessionFeed) -> usize {
    let page = timeline::read(shared, feed.id(), timeline::Page::Latest, 100)
        .await
        .unwrap();
    let Response::Timeline { page } = page else {
        panic!("expected timeline");
    };
    page.entries
        .iter()
        .filter(|entry| {
            matches!(
                &entry.kind,
                EntryKind::Notice {
                    notice: SessionNotice::PlanToolDisconnected,
                    ..
                }
            )
        })
        .count()
}

/// Whether `result` refuses for the plan tool, and with which owner.
fn refused_held<T>(result: &Result<T, Failure>) -> Option<bool> {
    match result {
        Err(Failure::Agent(AgentFailure::PlanToolDisconnected { held, .. })) => Some(*held),
        _ => None,
    }
}

/// The first planning message goes into the held queue; a later one stays
/// with whoever sent it.
#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_says_whether_the_queue_holds_the_message() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    let send = |text: &str| open::send(shared, session, Message::text(text), (SendHow::Auto, None));
    crate::sessions::modes::set(shared, session, ModeChange::Plan(true))
        .await
        .unwrap();
    journal.disconnect_plan_tool(true);
    assert_eq!(refused_held(&send("first").await), Some(true));
    assert_eq!(feed.detail().queue.len(), 1);

    journal.disconnect_plan_tool(false);
    followup::resume(shared, session).await.unwrap();
    tokio::time::timeout(crate::PATIENCE, async {
        while feed.summary().state != SessionState::Idle || !feed.detail().queue.is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    journal.disconnect_plan_tool(true);
    assert_eq!(refused_held(&send("later").await), Some(false));
    assert_eq!(feed.detail().queue, []);
    shared.close();
}

/// Resume answers with the refusal and leaves the queue held, then sends the
/// message once when the tool is back.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_resume_says_why_and_keeps_the_queue_held() {
    let (fixture, feed, journal, id) = holding().await;
    let shared = &fixture.shared;
    let session = feed.id();
    followup::set_parked(shared, Some(session), true).unwrap();
    followup::publish(shared, &feed);

    let refused = followup::resume(shared, session).await;
    let commands = shared.sessions.commands(session).unwrap();
    wait_for_actor(&commands).await;
    assert!(refused_held(&refused).is_some(), "{refused:?}");
    assert!(feed.detail().queue[0].parked);
    assert_eq!(sends(&journal), 0);
    assert_eq!(said(shared, &feed).await, 0, "Resume's answer says it");

    journal.disconnect_plan_tool(false);
    followup::resume(shared, session).await.unwrap();
    wait_for_actor(&commands).await;
    assert!(followup::recorded(shared, session, id).unwrap());
    assert_eq!(sends(&journal), 1);
    shared.close();
}

/// A drain has nobody to answer, so the timeline says why, once, and the row
/// stays.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_drain_records_why_once_and_keeps_the_message() {
    let (fixture, feed, journal, id) = holding().await;
    let shared = &fixture.shared;
    let commands = shared.sessions.commands(feed.id()).unwrap();
    for _ in 0..2 {
        commands.send(Command::Drain).await.unwrap();
        wait_for_actor(&commands).await;
    }

    let queue = feed.detail().queue;
    assert_eq!((queue[0].prompt_id, queue[0].parked), (Some(id), true));
    assert_eq!(sends(&journal), 0);
    assert_eq!(said(shared, &feed).await, 1);
    shared.close();
}

/// Send now has its sender's answer to say why, so nothing is recorded.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_send_now_answers_its_sender_alone() {
    let (fixture, feed, _, id) = holding().await;
    let shared = &fixture.shared;
    let refused = followup::send_now(shared, feed.id(), id).await;
    assert_eq!(refused_held(&refused), Some(true));
    assert!(feed.detail().queue[0].parked);
    assert_eq!(said(shared, &feed).await, 0);
    shared.close();
}

/// Continue at reset has nobody to answer either: refused for the plan tool,
/// it says why in the timeline and its switch goes.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_continue_at_reset_records_why() {
    let limited = [
        r#"{"step":"rate_window","status":"rejected","window":"five_hour","resets_in_s":1}"#,
        r#"{"step":"failure","kind":"rate_limit"}"#,
    ];
    let (fixture, feed, journal) =
        session_with_script(&limited.join("\n"), SessionModes::OFF).await;
    let shared = &fixture.shared;
    let session = feed.id();
    let work = Message::text("work");
    open::send(shared, session, work, (SendHow::Auto, None))
        .await
        .unwrap();
    until(|| matches!(feed.summary().state, SessionState::Failed { .. })).await;
    crate::sessions::modes::set(shared, session, ModeChange::Plan(true))
        .await
        .unwrap();
    journal.disconnect_plan_tool(true);

    let armed = crate::sessions::continue_at_reset(shared, session, true).await;
    assert!(
        matches!(&armed, Ok(Response::Session { summary }) if summary.continue_at.is_some()),
        "{armed:?}"
    );
    until(|| feed.summary().continue_at.is_none()).await;

    assert_eq!(said(shared, &feed).await, 1);
    assert_eq!(sends(&journal), 1);
    shared.close();
}

/// Waits until `reached` holds.
async fn until(reached: impl Fn() -> bool) {
    tokio::time::timeout(crate::PATIENCE, async {
        while !reached() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}
