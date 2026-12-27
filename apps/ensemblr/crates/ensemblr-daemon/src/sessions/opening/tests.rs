//! A Session's first turn.

use std::collections::BTreeMap;
use std::path::Path;

use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::control::Lineage;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, Token, block};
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

/// A pickup's first message: `prompt` and the issue's chip after it.
fn picked(prompt: &str) -> Message {
    let text = format!("{prompt} {}", issue().name);
    let at = |length: usize| u32::try_from(length).unwrap();
    Message {
        tokens: vec![Token {
            range: at(prompt.len() + 1)..at(text.len()),
            attachment: issue(),
        }],
        ..Message::text(text)
    }
}

#[test]
fn a_slash_command_goes_first_and_the_rest_of_the_preamble_follows_it() {
    let command = "/factory:maintain implement";
    assert_eq!(
        first_turn(&picked(command), Some("AFK is on."), Some("Rule.\n")),
        format!(
            "{command} https://linear.app/acme/issue/WEB-1\n\n{OPEN}\n\nAFK is on.\n{CLOSE}\n\nRule.\n\n{}",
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
    let message = picked("/factory:maintain implement");
    let texts = sent(Lineage::ROOT, message, second).await;
    assert!(texts[0].starts_with(first));
    assert!(texts[0].contains(&block(&issue())));
    assert!(texts[1].starts_with(second));
    assert!(!texts[1].contains(GENERAL));
}

/// Only an issue or a pull request has a URL to give a command: a file's chip
/// stays its reference in place and isn't listed again.
#[test]
fn a_file_in_a_command_stays_in_place() {
    let file = Attachment {
        kind: AttachmentKind::File,
        name: "lib.rs".to_owned(),
        path: "src/lib.rs".into(),
        ..issue()
    };
    let message = Message {
        tokens: vec![Token {
            range: 8..14,
            attachment: file.clone(),
        }],
        ..Message::text("/review lib.rs now")
    };
    assert_eq!(
        super::turn_text(None, None, &message),
        format!("/review {} now", block(&file))
    );
}

/// Puts later attached commands ahead of both the attachment and the preamble.
#[test]
fn later_commands_keep_their_attachments() {
    let message = Message {
        tray: vec![issue()],
        ..Message::text("/factory:adopt")
    };
    let text = super::turn_text(None, Some("AFK is on."), &message);
    assert!(text.starts_with("/factory:adopt\n\n"));
    assert!(text.contains(&block(&issue())));
    assert!(text.contains("AFK is on."));
}
