//! A Session's first turn.

use std::collections::BTreeMap;
use std::path::Path;

use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::control::Lineage;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, block};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{AutomationName, AutomationRef, AutomationRunId};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal, Script};
use ensemblr_policy::brief::{CLOSE, OPEN, compose_turn};

use super::first_turn;
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::sessions::{Opened, open};

/// The issue a pickup's first message attaches.
fn issue() -> Attachment {
    Attachment {
        kind: AttachmentKind::LinearIssue,
        name: "WEB-1".to_owned(),
        path: "https://linear.app/acme/issue/WEB-1".into(),
        bytes: 0,
        preview: None,
    }
}

/// A pickup's first message: `prompt` with the issue in the tray.
fn picked(prompt: &str) -> Message {
    Message {
        tray: vec![issue()],
        ..Message::text(prompt)
    }
}

/// The lineage of the Session a pickup started.
fn pickup() -> Lineage {
    Lineage {
        automation: Some(AutomationRef {
            project: ensemblr_core::ProjectId::from_uuid(uuid::Uuid::now_v7()),
            automation: AutomationName::new("triage").unwrap(),
            run: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
            pickup: true,
        }),
        ..Lineage::ROOT
    }
}

#[test]
fn a_slash_command_goes_first_and_the_rest_of_the_preamble_follows_it() {
    let prompt = "/factory:maintain implement https://linear.app/acme/issue/WEB-1";
    assert_eq!(
        first_turn(&picked(prompt), Some("AFK is on.")),
        format!(
            "{prompt}\n\n{OPEN}\n\nAFK is on.\n{CLOSE}\n\n{}",
            block(&issue())
        )
    );
    assert_eq!(first_turn(&Message::text("/go"), None), "/go");
}

#[test]
fn a_plain_prompt_follows_the_preamble_as_on_every_turn() {
    let message = picked("Fix it.");
    assert_eq!(
        first_turn(&message, Some("AFK is on.")),
        compose_turn(Some("AFK is on."), &message.compose())
    );
}

/// The texts the fake Harness got once `first` and then `second` were sent to
/// a Session of `lineage`.
async fn sent(lineage: Lineage, first: Message, second: &str) -> Vec<String> {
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
            harness: None,
            thinking: None,
            modes: SessionModes::OFF,
            linked: Vec::new(),
            worktree: None,
            lineage,
            name: None,
            prompt: None,
            prompt_id: None,
            start: true,
            started_by: None,
            brief: None,
        },
    )
    .await
    .unwrap();
    for message in [first, Message::text(second)] {
        open::send(shared, feed.id(), message, (SendHow::Queue, None))
            .await
            .unwrap();
    }
    let texts = tokio::time::timeout(crate::PATIENCE, async {
        loop {
            let texts: Vec<String> = journal
                .calls()
                .into_iter()
                .filter_map(|call| match call {
                    FakeCall::Send { text, .. } => Some(text),
                    _ => None,
                })
                .collect();
            if texts.len() == 2 {
                return texts;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    shared.close();
    texts
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pickup_session_runs_its_slash_command_with_the_issue() {
    let texts = sent(pickup(), picked("/factory:maintain implement"), "/again").await;
    assert!(
        texts[0].starts_with("/factory:maintain implement"),
        "{}",
        texts[0]
    );
    assert!(texts[0].ends_with(&block(&issue())), "{}", texts[0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_no_pickup_started_is_sent_what_it_always_was() {
    let message = picked("/factory:maintain implement");
    let texts = sent(Lineage::ROOT, message.clone(), "and then").await;
    assert!(texts[0].ends_with(&message.compose()), "{}", texts[0]);
}
