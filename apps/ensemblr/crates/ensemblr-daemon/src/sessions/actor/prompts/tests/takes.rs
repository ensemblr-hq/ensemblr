//! Who has a queued message a client asked to edit: the daemon answers from
//! its own records, whatever answer was lost and whoever else asked.

use ensemblr_core::SessionId;
use ensemblr_core::followup::{Disposition, SendHow};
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
    assert_eq!(asked(shared, session, id, loser), Taken::Another);
    crate::sessions::edit::reopen(shared, session)
        .await
        .unwrap();
    assert_eq!(asked(shared, session, id, loser), Taken::Another);
    shared.close();
}

/// A closed Session says who has a message as an open one does, and lets none
/// go that is still in its queue.
#[tokio::test(flavor = "multi_thread")]
async fn a_closed_session_answers_from_its_records_and_lets_no_row_go() {
    let (fixture, feed, _) = session().await;
    let shared = &fixture.shared;
    let (session, sent, left) = (feed.id(), prompt(), prompt());
    followup::push(shared, session, &Message::text("sent"), Some(sent)).unwrap();
    followup::publish(shared, &feed);
    followup::send_now(shared, session, sent).await.unwrap();

    crate::sessions::edit::close(shared, session).await.unwrap();
    assert_eq!(asked(shared, session, sent, click()), Taken::Session);
    assert_eq!(asked(shared, session, prompt(), click()), Taken::Unknown);
    followup::push(shared, session, &Message::text("left"), Some(left)).unwrap();
    assert!(matches!(
        takes::take(shared, session, left, click()),
        Err(Failure::SessionClosed { .. })
    ));

    crate::sessions::edit::reopen(shared, session)
        .await
        .unwrap();
    assert_eq!(asked(shared, session, sent, click()), Taken::Session);
    assert_eq!(asked(shared, session, left, click()), you("left"));
    shared.close();
}

/// A lost answer can be asked for again after any number of other edits: only
/// the message itself is forgotten, so its winner is told to use its own copy.
#[tokio::test(flavor = "multi_thread")]
async fn a_take_many_edits_ago_still_has_its_winner() {
    let (fixture, feed, _) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    let takes: Vec<_> = (0..33).map(|_| (prompt(), click())).collect();
    for (id, take) in &takes {
        followup::push(shared, session, &Message::text("edit"), Some(*id)).unwrap();
        assert_eq!(asked(shared, session, *id, *take), you("edit"));
    }

    let (first, winner) = takes[0];
    assert_eq!(asked(shared, session, first, click()), Taken::Another);
    assert_eq!(asked(shared, session, first, winner), Taken::Unknown);
    let (second, winner) = takes[1];
    assert_eq!(asked(shared, session, second, winner), you("edit"));
    shared.close();
}

/// Sends `text` to `session` under `id`, as `how` says.
async fn sent_under(
    shared: &std::sync::Arc<Shared>,
    session: SessionId,
    text: &str,
    (how, id): (SendHow, PromptId),
) -> Result<Response, Failure> {
    open::send(shared, session, Message::text(text), (how, Some(id))).await
}

/// The answers to a queued message's Send are lost and it is sent again: one
/// row, which one of two windows gets, and nothing is left to send.
#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_again_under_its_id_is_queued_once() {
    let (fixture, feed, journal) =
        session_with_script(r#"{"step":"pause","ms":60000}"#, SessionModes::OFF).await;
    let shared = &fixture.shared;
    let (session, id) = (feed.id(), prompt());
    sent_under(shared, session, "work", (SendHow::Auto, prompt()))
        .await
        .unwrap();
    for (text, how) in [
        ("then this", SendHow::Queue),
        ("sent again", SendHow::Queue),
        ("sent again", SendHow::Steer),
    ] {
        let sent = sent_under(shared, session, text, (how, id)).await;
        let queued = Response::Sent {
            disposition: Disposition::Queue,
        };
        assert_eq!(sent, Ok(queued), "{how:?}");
    }

    assert_eq!(asked(shared, session, id, click()), you("then this"));
    assert_eq!(asked(shared, session, id, click()), Taken::Another);
    crate::sessions::edit::interrupt(shared, session)
        .await
        .unwrap();
    followup::resume(shared, session).await.unwrap();
    wait_for_actor(&shared.sessions.commands(session).unwrap()).await;
    assert_eq!(sends(&journal), 1);
    assert!(!followup::recorded(shared, session, id).unwrap());
    shared.close();
}

/// How many rows `session`'s queue has in the store.
fn rows(shared: &Shared, session: SessionId) -> i64 {
    let count = "SELECT COUNT(*) FROM queued_messages WHERE session = ?1";
    let store = shared.state.store();
    store
        .read(|sql| Ok(sql.query_row(count, [session.to_string()], |row| row.get(0))?))
        .unwrap()
}

/// A release that queued a message twice under one id left two rows: they
/// show as one, and an edit, a removal, a delivery and a close each end both.
/// Closing counts one message.
#[tokio::test(flavor = "multi_thread")]
async fn rows_an_older_release_doubled_go_together() {
    for way in ["take", "remove", "deliver", "close"] {
        let (fixture, feed, journal) = session().await;
        let shared = &fixture.shared;
        let (session, id) = (feed.id(), prompt());
        followup::push(shared, session, &Message::text("twice"), Some(id)).unwrap();
        let double = "INSERT INTO queued_messages (session, position, text, message, parked)
             SELECT session, position + 1, text, message, parked FROM queued_messages";
        let doubled = shared
            .state
            .store()
            .local(|sql| Ok(sql.execute(double, [])?));
        assert_eq!(doubled.unwrap(), 1);
        followup::publish(shared, &feed);
        assert_eq!(feed.detail().queue.len(), 1, "{way}");

        match way {
            "take" => {
                assert_eq!(asked(shared, session, id, click()), you("twice"));
                assert_eq!(asked(shared, session, id, click()), Taken::Another);
            }
            "remove" => {
                followup::edit(shared, session, (&[], &[]), &[id]).unwrap();
            }
            "close" => {
                let closed = crate::sessions::edit::close(shared, session).await;
                assert_eq!(closed, Ok(Response::Closed { dropped: 1 }));
            }
            _ => {
                followup::resume(shared, session).await.unwrap();
                wait_for_actor(&shared.sessions.commands(session).unwrap()).await;
            }
        }
        assert_eq!(rows(shared, session), 0, "{way}");
        assert_eq!(sends(&journal), usize::from(way == "deliver"), "{way}");
        shared.close();
    }
}

/// Its answer was lost, another window took the row to edit, and this one
/// clicks Retry.
#[tokio::test(flavor = "multi_thread")]
async fn a_message_another_window_edits_is_refused_when_sent_again() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let (session, id) = (feed.id(), prompt());
    followup::push(shared, session, &Message::text("mine"), Some(id)).unwrap();
    assert_eq!(asked(shared, session, id, click()), you("mine"));

    for how in [SendHow::Auto, SendHow::Queue, SendHow::Steer] {
        let sent = sent_under(shared, session, "mine", (how, id)).await;
        let taken = Failure::Agent(AgentFailure::QueuedMessageTaken { session });
        assert_eq!(sent, Err(taken), "{how:?}");
    }
    assert_eq!(rows(shared, session), 0);
    assert_eq!(sends(&journal), 0);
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
