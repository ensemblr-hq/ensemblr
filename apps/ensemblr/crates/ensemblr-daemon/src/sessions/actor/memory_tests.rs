//! What a turn's preamble says of the shared memory.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_control::audience::MemoryUse;
use ensemblr_control::origin::Origin;
use ensemblr_core::control::Lineage;
use ensemblr_core::followup::SendHow;
use ensemblr_core::memory::{MemoryDraft, MemoryKind, MemoryPlace, SavedBy};
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{HarnessId, PermissionMode, SessionId};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal, Script};
use ensemblr_harness::{SessionStart, SpawnSettings};
use ensemblr_protocol::SessionState;

use super::{Spawn, spawn};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::memory::{self, Replaces};
use crate::sessions::{Position, SessionFeed, recorded};

/// The line that asks a caller who may save to do so.
const REMINDER: &str = "save it with mcp__ensemblr__ensemblr_save_memory before you answer.";

/// A daemon on the fake Harness with one memory, and what the Harness got.
async fn daemon() -> (Fixture, FakeJournal) {
    let journal = FakeJournal::default();
    let fixture = Fixture::with_config(|config| {
        let scripts = [
            ("hello", r#"{"step":"text","literal":"Hello."}"#),
            (
                "compacts",
                "{\"step\":\"compaction\",\"phase\":\"completed\"}\n\
                 {\"step\":\"text\",\"literal\":\"Hello.\"}",
            ),
        ]
        .map(|(name, text)| {
            let file = PathBuf::from(format!("{name}.jsonl"));
            (name.to_owned(), Script::parse(&file, text).unwrap())
        });
        config.fake = Some(FakeConfig {
            journal: Some(journal.clone()),
            ..FakeConfig::new(BTreeMap::from(scripts))
        });
    })
    .await;
    let note = MemoryDraft {
        name: "style".to_owned(),
        kind: MemoryKind::Feedback,
        description: "Answer briefly".to_owned(),
        text: "Three lines.".to_owned(),
    };
    let by = SavedBy::Imported;
    memory::save(
        &fixture.shared,
        MemoryPlace::All,
        note,
        &Replaces::User(None),
        by,
    )
    .unwrap();
    (fixture, journal)
}

/// What a new Harness process is started with.
struct Start {
    script: &'static str,
    memory: MemoryUse,
    native_memory: bool,
    modes: SessionModes,
}

impl Default for Start {
    /// The user's own Session on the shared memory, on `hello`.
    fn default() -> Self {
        Self {
            script: "hello",
            memory: MemoryUse::Everywhere,
            native_memory: false,
            modes: SessionModes::OFF,
        }
    }
}

/// Starts a Session's Harness as `start` says and runs its actor.
async fn running(fixture: &Fixture, start: Start) -> SessionId {
    let shared = &fixture.shared;
    let id = fixture.session(Lineage::ROOT, start.modes);
    let (_, record) = recorded(shared, id).unwrap();
    let feed = SessionFeed::new(id, fixture.workspace, record, SessionState::Idle, false);
    let feed = Arc::new(feed);
    shared.live.hub.put_session(Arc::clone(&feed));
    let origin = Origin {
        memory: start.memory,
        ..fixture.origin(id, Lineage::ROOT)
    };
    crate::control::server::registry(shared)
        .mint(origin)
        .unwrap();
    let mut settings = SpawnSettings::new(Path::new(&fixture.worktree));
    settings.model = Some(start.script.to_owned());
    let backend = shared.sessions.harnesses.backend(HarnessId::Fake).unwrap();
    let own = ensemblr_core::HarnessSessionId::from_uuid(id.uuid()).to_base();
    let session = backend
        .start(&settings, SessionStart::New(own))
        .await
        .unwrap();
    let harness = Spawn {
        id,
        workspace: fixture.workspace,
        harness: HarnessId::Fake,
        worktree: fixture.worktree.clone(),
        position: Position::default(),
        resumable: false,
        can_branch: false,
        pi_wired: false,
        native_memory: start.native_memory,
    };
    spawn(shared, &harness, session, feed);
    id
}

/// Sends each of `messages` to `session` in turn and answers what the Harness
/// got for each.
async fn turns(
    fixture: &Fixture,
    journal: &FakeJournal,
    session: SessionId,
    messages: &[&str],
) -> Vec<String> {
    let before = sends(journal).len();
    for message in messages {
        let how = (SendHow::Queue, None);
        crate::sessions::open::send(&fixture.shared, session, Message::text(*message), how)
            .await
            .unwrap();
    }
    tokio::time::timeout(crate::PATIENCE, async {
        loop {
            let texts = sends(journal);
            if texts.len() >= before + messages.len() {
                return texts[before..].to_vec();
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap()
}

/// The texts `journal` saw sent to the Harness.
fn sends(journal: &FakeJournal) -> Vec<String> {
    journal
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            FakeCall::Send { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// Which of `texts` carry the index.
fn indexed(texts: &[String]) -> Vec<bool> {
    texts
        .iter()
        .map(|text| text.contains("- style (feedback): Answer briefly"))
        .collect()
}

#[tokio::test]
async fn a_process_is_told_the_index_once_and_reminded_every_turn() {
    let (fixture, journal) = daemon().await;
    let session = running(&fixture, Start::default()).await;

    let texts = turns(&fixture, &journal, session, &["one", "two"]).await;

    assert_eq!(indexed(&texts), [true, false]);
    assert!(
        texts.iter().all(|text| text.contains(REMINDER)),
        "{texts:?}"
    );
    let resumed = running(&fixture, Start::default()).await;
    let texts = turns(&fixture, &journal, resumed, &["three"]).await;
    assert_eq!(indexed(&texts), [true], "a new process");
}

#[tokio::test]
async fn a_compaction_has_the_index_told_again() {
    let (fixture, journal) = daemon().await;
    let start = Start {
        script: "compacts",
        ..Start::default()
    };
    let session = running(&fixture, start).await;

    let texts = turns(&fixture, &journal, session, &["one", "two"]).await;

    assert_eq!(indexed(&texts), [true, true]);
}

#[tokio::test]
async fn a_slash_command_leaves_the_index_for_the_next_turn() {
    let (fixture, journal) = daemon().await;
    let session = running(&fixture, Start::default()).await;

    let texts = turns(&fixture, &journal, session, &["/probe", "one", "two"]).await;

    assert_eq!(indexed(&texts)[1..], [true, false], "{texts:?}");
}

#[tokio::test]
async fn only_a_caller_who_may_save_now_is_reminded() {
    let (fixture, journal) = daemon().await;
    let recalls = Start {
        memory: MemoryUse::Recall,
        ..Start::default()
    };
    let planning = Start {
        modes: SessionModes {
            plan: true,
            ..SessionModes::OFF
        },
        ..Start::default()
    };
    for start in [recalls, planning] {
        let session = running(&fixture, start).await;
        let texts = turns(&fixture, &journal, session, &["one"]).await;
        assert_eq!(indexed(&texts), [true]);
        assert!(!texts[0].contains(REMINDER), "{texts:?}");
    }

    fixture.mode(PermissionMode::ReadOnly);
    let session = running(&fixture, Start::default()).await;
    let texts = turns(&fixture, &journal, session, &["one"]).await;
    assert!(!texts[0].contains(REMINDER), "{texts:?}");
}

#[tokio::test]
async fn with_the_harnesses_own_memory_a_turn_is_the_message_alone() {
    let (fixture, journal) = daemon().await;
    let start = Start {
        native_memory: true,
        memory: MemoryUse::Off,
        ..Start::default()
    };
    let session = running(&fixture, start).await;

    let texts = turns(&fixture, &journal, session, &["one"]).await;

    assert_eq!(texts, ["one"]);
}
