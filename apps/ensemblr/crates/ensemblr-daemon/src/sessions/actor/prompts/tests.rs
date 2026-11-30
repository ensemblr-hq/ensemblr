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

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_prompt_survives_install_and_drains_when_admission_reopens() {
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
