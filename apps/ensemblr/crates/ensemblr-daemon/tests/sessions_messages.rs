//! A message with attachments (phase 8, Builder C): the daemon checks its
//! tokens against its text, keeps it whole in the timeline and the queue,
//! and gives the Harness the composed prompt, the tray first and each
//! token's attachment in its place.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_client::{
    AttachmentSource, ClientError, Failure, NewSession, QueuedMessage, SessionState,
};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, Token};
use ensemblr_core::timeline::EntryKind;
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal};
use support::sessions::{World, fake, follow_up};

/// "Read @README.md please", its token stored, and a paste in the tray.
async fn message(world: &World) -> Message {
    let readme = world
        .client
        .attach_path(world.workspace, "README.md")
        .await
        .unwrap();
    let paste = world
        .client
        .store_attachment(
            world.workspace,
            AttachmentSource::Text {
                text: "a long paste\nof two lines\n".to_owned(),
                kind: AttachmentKind::Text,
                name: "paste".to_owned(),
            },
        )
        .await
        .unwrap();
    Message {
        text: "Read README.md please".to_owned(),
        tokens: vec![Token {
            range: 5..14,
            attachment: readme,
        }],
        tray: vec![paste],
    }
}

fn readme_token(range: std::ops::Range<u32>) -> Token {
    Token {
        range,
        attachment: Attachment {
            kind: AttachmentKind::File,
            name: "README.md".to_owned(),
            path: "README.md".into(),
            bytes: 5,
            preview: None,
        },
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_harness_gets_the_composed_prompt() {
    let journal = FakeJournal::default();
    let config = FakeConfig {
        journal: Some(journal.clone()),
        ..fake(50.0)
    };
    let world = World::new(config, None).await;
    let message = message(&world).await;

    let session = world
        .client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace: world.workspace,
            model: Some("fake/hello".to_owned()),
            thinking: None,
            prompt: Some(message.clone()),
            modes: None,
            linked: Vec::new(),
            worktree: None,
        })
        .await
        .unwrap()
        .id;
    let mut follow = world.follow(session).await;
    follow.until_idle().await;

    let composed = message.compose();
    assert!(composed.starts_with("<attached_file path=\".context/attachments/"));
    assert!(composed.ends_with(
        "\n\nRead <attached_file path=\"README.md\" kind=\"file\" name=\"README.md\"/> please"
    ));
    let sent: Vec<String> = journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Send { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(sent, [composed]);
    let recorded = follow
        .view
        .entries
        .iter()
        .find_map(|entry| match &entry.kind {
            EntryKind::UserPrompt {
                text, tokens, tray, ..
            } => Some((text.clone(), tokens.clone(), tray.clone())),
            _ => None,
        });
    assert_eq!(recorded, Some((message.text, message.tokens, message.tray)));
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bad_token_range_is_refused() {
    let world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    world.follow(session).await.until_idle().await;
    let cuts_a_character = Message {
        text: "voilà README.md".to_owned(),
        tokens: vec![readme_token(4..5)],
        tray: Vec::new(),
    };
    let past_the_end = Message {
        tokens: vec![readme_token(7..40)],
        ..cuts_a_character.clone()
    };
    let overlapping = Message {
        tokens: vec![readme_token(7..16), readme_token(10..12)],
        ..cuts_a_character.clone()
    };

    for message in [cuts_a_character, past_the_end, overlapping] {
        let refused = world.client.send(session, message, SendHow::Auto).await;
        assert!(
            matches!(
                &refused,
                Err(ClientError::Daemon(Failure::InvalidRequest { field })) if field == "message"
            ),
            "{refused:?}"
        );
    }
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_message_keeps_its_attachments() {
    let mut world = World::new(fake(2.0), Some(&follow_up("queue"))).await;
    let message = message(&world).await;
    let session = world.open("long", "go").await.id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| view.summary.state == SessionState::Running)
        .await;

    let sent = world
        .client
        .send(session, message.clone(), SendHow::Auto)
        .await
        .unwrap();

    assert_eq!(sent, Disposition::Queue);
    follow
        .until(|view| view.summary.queued == 1 && view.detail.queue.len() == 1)
        .await;
    // Sent without an id, it is queued under one the daemon picked.
    let prompt_id = follow.view.detail.queue[0].prompt_id;
    assert!(prompt_id.is_some());
    let queued = |parked| {
        vec![QueuedMessage {
            prompt_id,
            message: message.clone(),
            parked,
        }]
    };
    assert_eq!(follow.view.detail.queue, queued(false));
    drop(follow);
    world.restart(None).await;
    assert_eq!(world.follow(session).await.view.detail.queue, queued(true));
    world.shutdown().await;
}
