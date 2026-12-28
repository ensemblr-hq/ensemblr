//! A message sent while a turn runs (spec 8; plan §5.1 #10): it Steers
//! into the turn, waits in the Session's queue and goes one per turn, or is
//! refused, as config.json's `followUpBehavior` says. The queue outlives a
//! restart, held, and a stop holds it.

use crate::support;
use crate::support::sessions::{Follow, World, fake, follow_up, prompts};
use ensemblr_client::{ClientError, Failure, QueuedMessage, SessionState, Taken};
use ensemblr_core::SessionId;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId, TakeId};
use ensemblr_core::timeline::{EntryKind, SessionNotice, TurnFailure};
use ensemblr_fake_harness::FakeConfig;

/// Slow enough that a message sent at once arrives while the turn runs.
const RATE: f64 = 2.0;

fn queued(texts: &[&str], parked: bool) -> Vec<(Message, bool)> {
    texts
        .iter()
        .map(|text| (Message::text(*text), parked))
        .collect()
}

/// `queue` without its prompt ids, which the daemon picks for a message
/// sent without one; each must have one.
fn plain(queue: &[QueuedMessage]) -> Vec<(Message, bool)> {
    queue
        .iter()
        .map(|queued| {
            assert!(queued.prompt_id.is_some(), "{queued:?} has no prompt id");
            (queued.message.clone(), queued.parked)
        })
        .collect()
}

/// Opens a Session on the fake script `script` and follows it until its turn
/// runs. Returns the Session and the subscription, which has seen every event.
async fn running(world: &World, script: &str) -> (SessionId, Follow) {
    let session = world.open(script, "go").await.id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.state == SessionState::Running)
        .await;
    (session, follow)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_steer_goes_into_the_turn_that_runs() {
    let world = World::new(fake(RATE), None).await;
    let (session, mut follow) = running(&world, "long").await;

    let sent = world
        .client
        .send_message(session, "also this")
        .await
        .unwrap();

    assert_eq!(sent, Disposition::Steer);
    follow.until(|view| prompts(&view.entries).len() == 2).await;
    assert_eq!(
        prompts(&follow.view.entries),
        [("go", false, 1), ("also this", true, 1)]
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn queued_messages_wait_and_go_one_per_turn() {
    let world = World::new(fake(RATE), Some(&follow_up("queue"))).await;
    let (session, mut follow) = running(&world, "slow").await;

    let second = world.client.send_message(session, "second").await.unwrap();
    let third = world.client.send_message(session, "third").await.unwrap();

    assert_eq!((second, third), (Disposition::Queue, Disposition::Queue));
    follow
        .until(|view| view.summary.queued == 2 && view.detail.queue.len() == 2)
        .await;
    assert_eq!(
        plain(&follow.view.detail.queue),
        queued(&["second", "third"], false)
    );
    follow
        .until(|view| prompts(&view.entries).len() == 3 && view.summary.queued == 0)
        .await;
    follow.until_idle().await;
    assert_eq!(
        prompts(&follow.view.entries),
        [("go", false, 1), ("second", false, 2), ("third", false, 3)]
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn block_refuses_a_message_while_a_turn_runs_but_a_steer_goes_in() {
    let world = World::new(fake(RATE), Some(&follow_up("block"))).await;
    let (session, _follow) = running(&world, "long").await;

    let refused = world.client.send_message(session, "not now").await;
    let steered = world
        .client
        .send(session, Message::text("but this"), SendHow::Steer)
        .await
        .unwrap();

    assert!(
        matches!(refused, Err(ClientError::Daemon(Failure::TurnRunning))),
        "{refused:?}"
    );
    assert_eq!(steered, Disposition::Steer);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queue_outlives_a_restart_held_and_goes_once_resumed() {
    let mut world = World::new(fake(RATE), Some(&follow_up("queue"))).await;
    let (session, follow) = running(&world, "long").await;
    world.client.send_message(session, "later").await.unwrap();
    drop(follow);

    world.restart(None).await;

    let summaries = world.client.subscribe_workspaces().await.unwrap();
    let summary = support::sessions::session_in(summaries.sessions(), session).unwrap();
    assert_eq!((summary.state, summary.queued), (SessionState::Idle, 1));
    let mut follow = world.follow(session).await;
    assert_eq!(plain(&follow.view.detail.queue), queued(&["later"], true));
    world.client.resume_queue(session).await.unwrap();
    follow
        .until(|view| !prompts(&view.entries).is_empty() && view.summary.queued == 0)
        .await;
    assert_eq!(prompts(&follow.view.entries), [("later", false, 2)]);
    drop(summaries);
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_holds_the_queue() {
    let world = World::new(fake(RATE), Some(&follow_up("queue"))).await;
    let (session, mut follow) = running(&world, "long").await;
    world.client.send_message(session, "later").await.unwrap();

    world.client.interrupt_session(session).await.unwrap();

    follow.until_idle().await;
    let interrupted = EntryKind::Failure {
        failure: TurnFailure::Interrupted,
        detail: None,
    };
    assert!(
        follow.kinds().contains(&&interrupted),
        "{:#?}",
        follow.view.entries
    );
    assert_eq!(plain(&follow.view.detail.queue), queued(&["later"], true));
    assert_eq!(prompts(&follow.view.entries).len(), 1);
    let seen = follow
        .view
        .detail
        .queue
        .iter()
        .filter_map(|queued| queued.prompt_id)
        .collect();
    world
        .client
        .edit_queue_from(
            session,
            vec![Message::text("sooner"), Message::text("later")],
            Vec::new(),
            seen,
        )
        .await
        .unwrap();
    follow
        .until(|view| view.summary.queued == 2 && view.detail.queue.len() == 2)
        .await;
    assert_eq!(
        plain(&follow.view.detail.queue),
        queued(&["sooner", "later"], true)
    );
    world.shutdown().await;
}

/// The turn runs the `slow` script, which ends by itself, so the queued
/// message goes next.
#[tokio::test(flavor = "multi_thread")]
async fn a_steer_the_harness_cant_take_goes_into_the_queue() {
    let world = World::new(
        FakeConfig {
            steers: false,
            ..fake(RATE)
        },
        None,
    )
    .await;
    let (session, mut follow) = running(&world, "slow").await;

    let sent = world
        .client
        .send(session, Message::text("now"), SendHow::Steer)
        .await
        .unwrap();

    assert_eq!(sent, Disposition::Queue);
    let notice = EntryKind::Notice {
        notice: SessionNotice::SteerQueued,
        detail: None,
    };
    follow
        .until(|view| view.entries.iter().any(|entry| entry.kind == notice))
        .await;
    follow
        .until(|view| prompts(&view.entries).len() == 2 && view.summary.queued == 0)
        .await;
    assert_eq!(
        prompts(&follow.view.entries),
        [("go", false, 1), ("now", false, 2)]
    );
    world.shutdown().await;
}

/// The opener's prompt goes without an id; the queued one keeps its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_prompt_sent_under_an_id_is_recorded_with_it_through_the_queue() {
    let world = World::new(fake(RATE), Some(&follow_up("queue"))).await;
    let (session, mut follow) = running(&world, "slow").await;
    let id = PromptId::from_uuid(uuid::Uuid::from_u128(7));

    let sent = world
        .client
        .send_as(session, Message::text("second"), (SendHow::Auto, Some(id)))
        .await
        .unwrap();

    assert_eq!(sent, Disposition::Queue);
    follow
        .until(|view| view.summary.queued == 1 && view.detail.queue.len() == 1)
        .await;
    assert_eq!(follow.view.detail.queue[0].prompt_id, Some(id));
    follow
        .until(|view| prompts(&view.entries).len() == 2 && view.summary.queued == 0)
        .await;
    let recorded: Vec<(&str, Option<PromptId>)> = follow
        .view
        .entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::UserPrompt {
                text, prompt_id, ..
            } => Some((text.as_str(), *prompt_id)),
            _ => None,
        })
        .collect();
    assert_eq!(recorded, [("go", None), ("second", Some(id))]);
    world.shutdown().await;
}

/// The client saw only `a` when it edits it, so `b`, queued since, stays. The
/// second send of `b` finds it gone from the queue and sends nothing.
#[tokio::test(flavor = "multi_thread")]
async fn send_now_sends_a_queued_message_once_and_an_edit_keeps_one_queued_since() {
    let world = World::new(fake(RATE), Some(&follow_up("queue"))).await;
    let (session, mut follow) = running(&world, "long").await;
    let (a, b) = (
        PromptId::from_uuid(uuid::Uuid::from_u128(1)),
        PromptId::from_uuid(uuid::Uuid::from_u128(2)),
    );
    for (text, id) in [("a", a), ("b", b)] {
        world
            .client
            .send_as(session, Message::text(text), (SendHow::Auto, Some(id)))
            .await
            .unwrap();
    }

    world
        .client
        .edit_queue_from(session, vec![Message::text("a2")], vec![Some(a)], vec![a])
        .await
        .unwrap();
    follow
        .until(|view| {
            let queue = &view.detail.queue;
            queue.len() == 2 && queue[0].message == Message::text("a2")
        })
        .await;
    let ids: Vec<_> = follow
        .view
        .detail
        .queue
        .iter()
        .map(|q| q.prompt_id)
        .collect();
    assert_eq!(ids, [Some(a), Some(b)]);

    let sent = world.client.send_queued(session, b).await.unwrap();
    let again = world.client.send_queued(session, b).await.unwrap();

    assert_eq!(sent, Some(Disposition::Steer));
    assert_eq!(again, None);
    follow
        .until(|view| view.detail.queue.len() == 1 && prompts(&view.entries).len() == 2)
        .await;
    assert_eq!(
        prompts(&follow.view.entries),
        [("go", false, 1), ("b", true, 1)]
    );
    world.shutdown().await;
}

/// The message stays second, not sent to the back behind `c`.
#[tokio::test(flavor = "multi_thread")]
async fn send_now_a_harness_cant_steer_keeps_the_message_in_its_place() {
    let world = World::new(
        FakeConfig {
            steers: false,
            ..fake(RATE)
        },
        Some(&follow_up("queue")),
    )
    .await;
    let (session, mut follow) = running(&world, "long").await;
    let ids: Vec<_> = (1..=3)
        .map(|n| PromptId::from_uuid(uuid::Uuid::from_u128(n)))
        .collect();
    for (text, id) in ["a", "b", "c"].into_iter().zip(&ids) {
        world
            .client
            .send_as(session, Message::text(text), (SendHow::Auto, Some(*id)))
            .await
            .unwrap();
    }

    let sent = world.client.send_queued(session, ids[1]).await.unwrap();

    assert_eq!(sent, Some(Disposition::Queue));
    let in_place: Vec<_> = ids.iter().copied().map(Some).collect();
    follow
        .until(|view| {
            let queued: Vec<_> = view.detail.queue.iter().map(|q| q.prompt_id).collect();
            queued == in_place
        })
        .await;
    world.shutdown().await;
}

/// Queueing is the case where a refusal at send time would come too late.
#[tokio::test(flavor = "multi_thread")]
async fn a_factory_command_the_session_cant_run_is_neither_sent_nor_queued() {
    let world = World::new(fake(RATE), Some(&follow_up("queue"))).await;
    let session = world.open("no-build", "go").await.id;
    let follow = world.follow(session).await;
    for how in [SendHow::Steer, SendHow::Queue] {
        let sent = world
            .client
            .send(session, Message::text("/factory:build it"), how)
            .await;
        assert!(
            matches!(
                &sent,
                Err(ClientError::Daemon(Failure::CommandUnavailable { command }))
                    if command == "factory:build"
            ),
            "{how:?}: {sent:?}"
        );
    }

    assert_eq!(follow.view.summary.queued, 0);
    world
        .client
        .send_message(session, "/factory:maintain implement")
        .await
        .unwrap();
    world.shutdown().await;
}

/// A queued message's refusal comes with no caller to answer.
#[tokio::test(flavor = "multi_thread")]
async fn a_queued_factory_command_the_session_cant_run_stays_parked_and_says_why() {
    let mut world = World::new(fake(RATE), Some(&follow_up("queue"))).await;
    let (session, follow) = running(&world, "long").await;
    world
        .client
        .send_message(session, "/factory:build it")
        .await
        .unwrap();
    drop(follow);
    let mut restricted = fake(RATE);
    let no_build = restricted.scripts["no-build"].clone();
    std::sync::Arc::make_mut(&mut restricted.scripts).insert("long".to_owned(), no_build);
    world.restart(Some(restricted)).await;
    let mut follow = world.follow(session).await;

    world.client.resume_queue(session).await.unwrap();

    let refused = EntryKind::Notice {
        notice: SessionNotice::CommandUnavailable {
            command: "factory:build".to_owned(),
        },
        detail: None,
    };
    follow
        .until(|view| {
            view.entries.iter().any(|entry| entry.kind == refused)
                && view.detail.queue.iter().all(|queued| queued.parked)
        })
        .await;
    assert_eq!(prompts(&follow.view.entries), []);
    assert_eq!(
        plain(&follow.view.detail.queue),
        queued(&["/factory:build it"], true)
    );
    world.shutdown().await;
}

/// Take id `n`.
fn click(n: u128) -> TakeId {
    TakeId::from_uuid(uuid::Uuid::from_u128(n))
}

/// Concurrent clients recover a queued message once, including inline links and the tray.
#[tokio::test(flavor = "multi_thread")]
async fn two_clients_take_a_queued_message_for_edit_once() {
    use ensemblr_core::{
        attachment::{Attachment, AttachmentKind},
        message::Token,
    };
    let world = World::new(fake(RATE), Some(&follow_up("queue"))).await;
    let (session, _follow) = running(&world, "long").await;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let message = Message {
        text: "PS-123".to_owned(),
        tokens: vec![Token {
            range: 0..6,
            attachment: Attachment {
                kind: AttachmentKind::GithubIssue,
                name: "PS-123".to_owned(),
                path: "https://github.com/example/sample/issues/123".into(),
                bytes: 0,
                preview: None,
            },
        }],
        tray: vec![Attachment {
            kind: AttachmentKind::Text,
            name: "Notes".to_owned(),
            path: "notes.txt".into(),
            bytes: 4,
            preview: Some("notes".to_owned()),
        }],
    };
    world
        .client
        .send_as(session, message.clone(), (SendHow::Queue, Some(id)))
        .await
        .unwrap();
    let (a, b) = tokio::join!(
        world.client.take_queued(session, id, click(1)),
        world.client.take_queued(session, id, click(2))
    );
    let (a, b) = (a.unwrap(), b.unwrap());
    let won = Taken::You { message };
    assert!(
        (&a, &b) == (&won, &Taken::Another) || (&a, &b) == (&Taken::Another, &won),
        "{a:?}, {b:?}"
    );
    let winner = click(if a == won { 1 } else { 2 });
    let again = world.client.take_queued(session, id, winner).await.unwrap();
    assert_eq!(again, won, "its answer may have been lost");
    world.shutdown().await;
}

/// Editing a message already sent returns no content for the composer to restore.
#[tokio::test(flavor = "multi_thread")]
async fn a_sent_message_cannot_be_taken_back_for_edit() {
    let world = World::new(fake(RATE), None).await;
    let (session, _follow) = running(&world, "long").await;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    world
        .client
        .send_as(session, Message::text("sent"), (SendHow::Steer, Some(id)))
        .await
        .unwrap();
    let taken = world.client.take_queued(session, id, click(1)).await;
    assert_eq!(taken.unwrap(), Taken::Session);
    world.shutdown().await;
}
