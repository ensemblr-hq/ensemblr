//! Who has a queued message a client asked to edit: the daemon answers from
//! its own records, whatever answer was lost and whoever else asked.

use ensemblr_core::SessionId;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, PromptId, TakeId};
use ensemblr_core::modes::SessionModes;
use ensemblr_protocol::{AgentFailure, Failure, Response, Taken};

use super::{sends, session, session_with_script, wait_for_actor};
use crate::sessions::{followup, open, takes};
use crate::shared::Shared;

/// A new prompt id.
fn prompt() -> PromptId {
    PromptId::from_uuid(uuid::Uuid::now_v7())
}

/// A new take's id.
fn click() -> TakeId {
    TakeId::from_uuid(uuid::Uuid::now_v7())
}

/// What `take` is told when it asks for `id` in `session`'s queue.
fn asked(shared: &std::sync::Arc<Shared>, session: SessionId, id: PromptId, take: TakeId) -> Taken {
    match takes::take(shared, session, id, take).unwrap() {
        Response::TakenQueued { taken } => taken,
        other => panic!("expected who has it, got {other:?}"),
    }
}

/// `text`, taken.
fn you(text: &str) -> Taken {
    Taken::You {
        message: Message::text(text),
    }
}

/// The winner's answer was lost, or the loser's, while the winner still edits.
#[tokio::test(flavor = "multi_thread")]
async fn a_take_asked_again_gets_the_answer_it_had() {
    let (fixture, feed, _) = session().await;
    let shared = &fixture.shared;
    let (session, id) = (feed.id(), prompt());
    followup::push(shared, session, &Message::text("recover this"), Some(id)).unwrap();
    let (winner, loser) = (click(), click());

    assert_eq!(asked(shared, session, id, winner), you("recover this"));
    assert_eq!(asked(shared, session, id, loser), Taken::Another);
    assert_eq!(asked(shared, session, id, loser), Taken::Another);
    assert_eq!(asked(shared, session, id, winner), you("recover this"));
    assert_eq!(feed.detail().queue, []);

    crate::sessions::edit::close(shared, session).await.unwrap();
    assert_eq!(
        asked(shared, session, id, winner),
        you("recover this"),
        "another window closed the Session meanwhile"
    );
    assert!(matches!(
        takes::take(shared, session, id, loser),
        Err(Failure::SessionClosed { .. })
    ));
    shared.close();
}

/// A message sent from the queue is answered from the store, so it doesn't
/// matter that a restarted daemon's view of the Session begins empty.
#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_long_ago_is_the_sessions() {
    let (fixture, feed, _) = session().await;
    let (session, id) = (feed.id(), prompt());
    followup::push(&fixture.shared, session, &Message::text("sent"), Some(id)).unwrap();
    followup::publish(&fixture.shared, &feed);
    followup::send_now(&fixture.shared, session, id)
        .await
        .unwrap();
    assert_eq!(asked(&fixture.shared, session, id, click()), Taken::Session);

    let config = fixture.shared.config.clone();
    fixture.shared.close();
    drop(feed);
    let shared = Shared::open(config).unwrap();
    assert!(!shared.live.hub.session(session).unwrap().has_prompt(id));
    assert_eq!(asked(&shared, session, id, click()), Taken::Session);
    shared.close();
}

/// Between a take and its answer the daemon restarts: a row it never took is
/// still there, and a take it forgot is unknown, never somebody's.
#[tokio::test(flavor = "multi_thread")]
async fn a_restart_forgets_takes_and_keeps_rows() {
    let (fixture, feed, _) = session().await;
    let session = feed.id();
    let (taken, waiting) = (prompt(), prompt());
    let texts = [(taken, "taken"), (waiting, "waiting")];
    for (id, text) in texts {
        followup::push(&fixture.shared, session, &Message::text(text), Some(id)).unwrap();
    }
    let (first, second) = (click(), click());
    assert_eq!(asked(&fixture.shared, session, taken, first), you("taken"));

    let config = fixture.shared.config.clone();
    fixture.shared.close();
    drop(feed);
    let shared = Shared::open(config).unwrap();
    assert_eq!(asked(&shared, session, taken, first), Taken::Unknown);
    assert_eq!(asked(&shared, session, taken, second), Taken::Unknown);
    assert_eq!(asked(&shared, session, waiting, second), you("waiting"));
    shared.close();
}

/// A message being delivered stays in its row; one that isn't there any more
/// is answered for all the same.
#[tokio::test(flavor = "multi_thread")]
async fn a_row_being_delivered_is_refused_and_a_taken_one_is_not() {
    let (fixture, feed, _) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    let (gone, delivered) = (prompt(), prompt());
    let take = click();
    followup::push(shared, session, &Message::text("gone"), Some(gone)).unwrap();
    assert_eq!(asked(shared, session, gone, take), you("gone"));
    followup::push(shared, session, &Message::text("next"), Some(delivered)).unwrap();
    let claim = followup::claim(shared, &feed, delivered).unwrap();

    assert!(matches!(
        takes::take(shared, session, delivered, click()),
        Err(Failure::TurnRunning)
    ));
    assert_eq!(asked(shared, session, gone, take), you("gone"));
    assert_eq!(asked(shared, session, gone, click()), Taken::Another);
    drop(claim);
    assert_eq!(asked(shared, session, delivered, click()), you("next"));
    shared.close();
}

/// Refuse, Edit, send, Resume sends the edited message and no other. Two
/// windows get one copy between them, and a restart's queue recovery in
/// between changes nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_message_edited_from_its_row_is_sent_once() {
    for restart in [false, true] {
        let plan = SessionModes {
            plan: true,
            ..SessionModes::OFF
        };
        let (fixture, feed, journal) =
            session_with_script(r#"{"step":"pause","ms":60000}"#, plan).await;
        let shared = &fixture.shared;
        let (session, refused) = (feed.id(), prompt());
        let how = (SendHow::Auto, Some(refused));
        journal.disconnect_plan_tool(true);
        let first = open::send(shared, session, Message::text("plan this"), how).await;
        assert!(
            matches!(
                first,
                Err(Failure::Agent(AgentFailure::PlanToolDisconnected {
                    held: true,
                    ..
                }))
            ),
            "{first:?}"
        );
        if restart {
            followup::recover_queues(&mut shared.state.store()).unwrap();
            followup::publish(shared, &feed);
        }
        journal.disconnect_plan_tool(false);

        assert_eq!(asked(shared, session, refused, click()), you("plan this"));
        assert_eq!(asked(shared, session, refused, click()), Taken::Another);
        let how = (SendHow::Auto, Some(prompt()));
        open::send(shared, session, Message::text("plan that"), how)
            .await
            .unwrap();
        followup::resume(shared, session).await.unwrap();
        wait_for_actor(&shared.sessions.commands(session).unwrap()).await;

        assert_eq!(sends(&journal), 1);
        assert_eq!(feed.detail().queue, []);
        shared.close();
    }
}
