//! A Session's first turn.

use std::collections::BTreeMap;
use std::path::Path;

use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::control::Lineage;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, block};
use ensemblr_core::modes::SessionModes;
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal, Script};
use ensemblr_policy::brief::{CLOSE, OPEN, compose_turn};

use super::first_turn;
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::sessions::{Opened, open};

/// The repository's `prompts.general`.
const GENERAL: &str = "Answer briefly.";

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

#[test]
fn a_slash_command_goes_first_and_the_rest_of_the_preamble_follows_it() {
    let prompt = "/factory:maintain implement https://linear.app/acme/issue/WEB-1";
    assert_eq!(
        first_turn(&picked(prompt), Some("AFK is on."), Some("Rule.\n")),
        format!(
            "{prompt}\n\n{OPEN}\n\nAFK is on.\n{CLOSE}\n\nRule.\n\n{}",
            block(&issue())
        )
    );
    assert_eq!(first_turn(&Message::text("/go"), None, None), "/go");
}

#[test]
fn a_plain_message_follows_the_preamble_and_the_general_prompt() {
    let message = picked("Fix it.");
    assert_eq!(
        first_turn(&message, Some("AFK is on."), Some("Rule.")),
        compose_turn(
            Some("AFK is on."),
            &format!("Rule.\n\n{}", message.compose())
        )
    );
    assert_eq!(
        first_turn(&message, Some("AFK is on."), None),
        compose_turn(Some("AFK is on."), &message.compose())
    );
}

/// The texts the fake Harness got once `first` and then `second` were sent to
/// a Session of `lineage` in a repository that sets `prompts.general`.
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
    shared
        .state
        .records_mut()
        .workspaces
        .get_mut(&fixture.workspace)
        .unwrap()
        .settings
        .settings
        .prompts
        .general = Some(GENERAL.to_owned());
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
async fn only_the_first_message_of_a_chat_carries_the_general_prompt() {
    let child = Lineage {
        depth: 1,
        ..Lineage::ROOT
    };
    for lineage in [Lineage::ROOT, child] {
        let texts = sent(lineage, Message::text("Fix it."), "and then").await;
        assert!(
            texts[0].ends_with(&format!("{GENERAL}\n\nFix it.")),
            "{}",
            texts[0]
        );
        assert!(!texts[1].contains(GENERAL), "{}", texts[1]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_typed_slash_command_still_reaches_the_harness_first() {
    let texts = sent(Lineage::ROOT, Message::text("/review"), "and then").await;
    assert!(texts[0].starts_with("/review\n\n"), "{}", texts[0]);
    assert!(texts[0].contains(GENERAL), "{}", texts[0]);
}

/// Keeps later commands ahead of the mode preamble without changing ordinary prompts.
#[test]
fn later_commands_lead_the_preamble() {
    for command in [
        "/factory:maintain implement https://example.com/1",
        "/factory:adopt",
        "/go",
    ] {
        assert_eq!(
            super::turn_text(None, Some("AFK is on."), &Message::text(command)),
            format!("{command}\n\n{}", compose_turn(Some("AFK is on."), ""))
        );
    }
    assert_eq!(
        super::turn_text(None, Some("AFK is on."), &Message::text("hello")),
        compose_turn(Some("AFK is on."), "hello")
    );
}

/// Sends Factory through the durable queue on both the opening and subsequent turn.
#[tokio::test(flavor = "multi_thread")]
async fn queued_factory_commands_lead_every_turn() {
    let first = "/factory:maintain implement https://linear.app/acme/issue/WEB-1";
    let second = "/factory:adopt";
    let texts = sent(Lineage::ROOT, picked(first), second).await;
    assert!(texts[0].starts_with(first));
    assert!(texts[0].contains(&block(&issue())));
    assert!(texts[1].starts_with(second));
    assert!(!texts[1].contains(GENERAL));
}

/// Puts later attached commands ahead of both the attachment and the preamble.
#[test]
fn later_commands_keep_their_attachments() {
    let message = picked("/factory:adopt");
    let text = super::turn_text(None, Some("AFK is on."), &message);
    assert!(text.starts_with("/factory:adopt\n\n"));
    assert!(text.contains(&block(&issue())));
    assert!(text.contains("AFK is on."));
}
