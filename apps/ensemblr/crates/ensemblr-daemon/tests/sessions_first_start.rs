//! A new Session's first start: a message that arrives while its Harness
//! starts waits for it, so one Harness and one actor run and the message
//! reaches them, instead of a second start beginning beside the first.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::time::Duration;

use ensemblr_client::{Client, ClientError, Failure, NewSession};
use ensemblr_core::SessionId;
use ensemblr_core::message::Message;
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};
use support::sessions::{PATIENCE, World, fake};

/// The texts the Harness was sent or steered.
fn sent(journal: &FakeJournal) -> Vec<String> {
    journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Send { text, .. } | FakeCall::Steer { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_while_a_new_session_starts_waits_for_that_start() {
    let journal = FakeJournal::default();
    let config = FakeConfig {
        journal: Some(journal.clone()),
        start_delay: Some(Duration::from_millis(800)),
        ..fake(50.0)
    };
    let world = World::new(config, None).await;
    let id: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d99".parse().unwrap();
    let opening = {
        let client = world.client.clone();
        let workspace = world.workspace;
        tokio::spawn(async move {
            client
                .open_session(NewSession {
                    prompt_id: None,
                    id: Some(id),
                    workspace,
                    model: Some("fake/hello".to_owned()),
                    thinking: None,
                    prompt: Some(Message::text("first")),
                    modes: None,
                    linked: Vec::new(),
                    worktree: None,
                })
                .await
        })
    };
    let other = Client::connect(world.daemon.as_ref().unwrap().socket(), "second sender")
        .await
        .unwrap();

    // The Session exists once its open is recorded; its Harness still starts.
    let answer = tokio::time::timeout(PATIENCE, async {
        loop {
            match other.send_message(id, "second").await {
                Err(ClientError::Daemon(Failure::UnknownSession { .. })) => {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                answer => break answer,
            }
        }
    })
    .await
    .unwrap();

    answer.unwrap();
    opening.await.unwrap().unwrap();
    tokio::time::timeout(PATIENCE, async {
        while sent(&journal).len() < 2 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let starts = journal
        .calls()
        .iter()
        .filter(|call| matches!(call, FakeCall::Start(_)))
        .count();
    assert_eq!(starts, 1, "one Harness: {:#?}", journal.calls());
    let mut texts = sent(&journal);
    texts.sort();
    assert_eq!(texts, ["first", "second"]);
    world.shutdown().await;
}
