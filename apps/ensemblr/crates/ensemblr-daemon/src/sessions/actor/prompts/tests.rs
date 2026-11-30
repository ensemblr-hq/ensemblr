//! Follow-up admission while an update owns the gate.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::control::Lineage;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::modes::SessionModes;
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal, Script};
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};

use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::sessions::actor::Command;
use crate::sessions::{Opened, followup, open};

/// Opens a Session on a fake Harness and returns its fixture, feed and send journal.
async fn session() -> (
    Fixture,
    std::sync::Arc<crate::hub::sessions::SessionFeed>,
    FakeJournal,
) {
    let journal = FakeJournal::default();
    let fixture = Fixture::with_config(|config| {
        let script = Script::parse(
            Path::new("hello.jsonl"),
            r#"{"step":"text","literal":"Hello."}"#,
        )
        .unwrap();
        config.fake = Some(FakeConfig {
            journal: Some(journal.clone()),
            ..FakeConfig::new(BTreeMap::from([("hello".to_owned(), script)]))
        });
    })
    .await;
    let shared = &fixture.shared;
    let feed = open(
        shared,
        Opened {
            id: None,
            workspace: fixture.workspace,
            model: Some("fake/hello".to_owned()),
            thinking: None,
            modes: SessionModes::OFF,
            linked: Vec::new(),
            worktree: None,
            lineage: Lineage::ROOT,
            name: None,
            prompt: None,
            prompt_id: None,
            start: true,
        },
    )
    .await
    .unwrap();
    (fixture, feed, journal)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_prompt_commit_does_not_start_the_harness_turn() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute_batch(
                "CREATE TEMP TRIGGER reject_prompt BEFORE INSERT ON timeline
             WHEN NEW.kind = 'user_prompt' BEGIN SELECT RAISE(ABORT, 'fixture'); END;",
            )?;
            Ok(())
        })
        .unwrap();
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let result = open::send(
        shared,
        feed.id(),
        Message::text("keep this prompt"),
        (ensemblr_core::followup::SendHow::Queue, Some(id)),
    )
    .await;
    assert_eq!(
        result.unwrap_err(),
        ensemblr_protocol::Failure::PromptNotSaved
    );
    assert!(!followup::recorded(shared, feed.id(), id).unwrap());
    assert!(
        !journal
            .calls()
            .iter()
            .any(|call| matches!(call, FakeCall::Send { .. }))
    );
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_prompt_retries_when_the_store_unlocks_before_the_deadline() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let path = shared.config.places.database();
    let (ready, locked) = oneshot::channel();
    let writing = tokio::task::spawn_blocking(move || {
        let other = rusqlite::Connection::open(path).unwrap();
        other.execute_batch("BEGIN IMMEDIATE").unwrap();
        ready.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        other.execute_batch("COMMIT").unwrap();
    });
    locked.await.unwrap();
    for _ in 0..2 {
        open::send(
            shared,
            feed.id(),
            Message::text("commit before sending"),
            (ensemblr_core::followup::SendHow::Queue, Some(id)),
        )
        .await
        .unwrap();
    }
    writing.await.unwrap();
    assert!(followup::recorded(shared, feed.id(), id).unwrap());
    assert_eq!(
        journal
            .calls()
            .iter()
            .filter(|call| matches!(call, FakeCall::Send { .. }))
            .count(),
        1
    );
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_prompt_that_cannot_commit_keeps_its_queue_row() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    followup::push(shared, feed.id(), &Message::text("still queued"), Some(id)).unwrap();
    followup::publish(shared, &feed);
    let other = rusqlite::Connection::open(shared.config.places.database()).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let result = followup::send_now(shared, feed.id(), id).await;
    assert_eq!(
        result.unwrap_err(),
        ensemblr_protocol::Failure::PromptNotSaved
    );
    assert!(!followup::recorded(shared, feed.id(), id).unwrap());
    assert_eq!(feed.detail().queue[0].prompt_id, Some(id));
    assert!(
        !journal
            .calls()
            .iter()
            .any(|call| matches!(call, FakeCall::Send { .. }))
    );
    other.execute_batch("ROLLBACK").unwrap();
    shared.close();
}

/// Verifies durable identity and a single Harness send across a queued prompt retry.
#[tokio::test(flavor = "multi_thread")]
async fn a_legacy_queue_id_survives_a_retry_and_a_committed_prompt_is_never_resent() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "INSERT INTO queued_messages (session, position, text, parked)
             VALUES (?1, 1, 'legacy queued prompt', 0)",
                [session.to_string()],
            )?;
            Ok(())
        })
        .unwrap();
    followup::name_legacy(shared, session).unwrap();
    followup::publish(shared, &feed);
    let id = feed.detail().queue[0].prompt_id.unwrap();
    followup::name_legacy(shared, session).unwrap();
    followup::publish(shared, &feed);
    assert_eq!(feed.detail().queue[0].prompt_id, Some(id));

    open::send(
        shared,
        session,
        Message::text("legacy queued prompt"),
        (ensemblr_core::followup::SendHow::Queue, Some(id)),
    )
    .await
    .unwrap();
    assert!(followup::recorded(shared, session, id).unwrap());
    followup::send_now(shared, session, id).await.unwrap();
    assert_eq!(
        feed.detail().queue,
        [] as [ensemblr_protocol::QueuedMessage; 0]
    );
    assert_eq!(
        journal
            .calls()
            .iter()
            .filter(|call| matches!(call, FakeCall::Send { .. }))
            .count(),
        1
    );
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_prompt_survives_install_and_drains_when_admission_reopens() {
    let (fixture, feed, journal) = session().await;
    let shared = &fixture.shared;
    let session = feed.id();
    let prompt = PromptId::from_uuid(uuid::Uuid::now_v7());
    shared.updates.set_installing_for_test(true);
    followup::push(shared, session, &Message::text("queued"), Some(prompt)).unwrap();
    followup::publish(shared, &feed);
    let commands = shared.sessions.commands(session).unwrap();
    commands.send(Command::Drain).await.unwrap();
    let (done, answered) = oneshot::channel();
    commands.send(Command::MarkRead { done }).await.unwrap();
    answered.await.unwrap().unwrap();

    assert_eq!(feed.detail().queue[0].prompt_id, Some(prompt));
    assert!(!feed.has_prompt(prompt));
    assert!(followup::send_now(shared, session, prompt).await.is_err());
    assert_eq!(feed.detail().queue[0].prompt_id, Some(prompt));

    shared.updates.set_installing_for_test(false);
    let sends = || {
        journal
            .calls()
            .into_iter()
            .filter(|call| matches!(call, FakeCall::Send { .. }))
            .count()
    };
    timeout(Duration::from_secs(5), async {
        while !feed.has_prompt(prompt) || sends() == 0 || !feed.detail().queue.is_empty() {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();

    assert_eq!(
        feed.detail().queue,
        Vec::<ensemblr_protocol::QueuedMessage>::new()
    );
    assert_eq!(sends(), 1);
    assert!(followup::recorded(shared, session, prompt).unwrap());
    shared.close();
}
