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
use ensemblr_core::permission::RefuseReason;
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{HarnessId, PermissionMode, SessionId};
use ensemblr_fake_harness::{FakeCall, FakeConfig, FakeJournal, Script};
use ensemblr_harness::{SessionStart, SpawnSettings};
use ensemblr_protocol::{RequestId, Response, SessionState};
use serde_json::json;

use super::{Spawn, spawn};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::memory::{self, Replaces};
use crate::outbox::{ConnectionId, Outbox, Subscriber};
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
        let home = config.places.root.join("test-home");
        config.harness_homes.home = home.clone();
        let mut scripts = BTreeMap::from(scripts);
        let text = json!({
            "step": "tool", "name": "Write",
            "input": {"file_path": home.join(".claude/projects/repo/memory/note.md")},
            "result": "saved", "permission": {"wait_ms": 1000, "on_timeout": "deny"}
        })
        .to_string();
        scripts.insert(
            "remembers".to_owned(),
            Script::parse(Path::new("remembers.jsonl"), &text).unwrap(),
        );
        config.fake = Some(FakeConfig {
            journal: Some(journal.clone()),
            ..FakeConfig::new(scripts)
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
    let id = fixture.session(Lineage::ROOT, start.modes);
    let origin = Origin {
        memory: start.memory,
        ..fixture.origin(id, Lineage::ROOT)
    };
    crate::control::server::registry(&fixture.shared)
        .mint(origin)
        .unwrap();
    let mut settings = SpawnSettings::new(Path::new(&fixture.worktree));
    settings.model = Some(start.script.to_owned());
    settings.native_memory = start.native_memory;
    run(fixture, id, &settings).await;
    id
}

/// Starts the fake Harness of the recorded Session `id` with `settings` and
/// runs its actor.
async fn run(fixture: &Fixture, id: SessionId, settings: &SpawnSettings) {
    let shared = &fixture.shared;
    let (_, record) = recorded(shared, id).unwrap();
    let feed = SessionFeed::new(id, fixture.workspace, record, SessionState::Idle, false);
    let feed = Arc::new(feed);
    shared.live.hub.put_session(Arc::clone(&feed));
    let backend = shared.sessions.harnesses.backend(HarnessId::Fake).unwrap();
    let own = ensemblr_core::HarnessSessionId::from_uuid(id.uuid()).to_base();
    let session = backend
        .start(settings, SessionStart::New(own))
        .await
        .unwrap();
    let harness = Spawn {
        id,
        workspace: fixture.workspace,
        harness: HarnessId::Fake,
        worktree: settings.working_directory.clone(),
        position: Position::default(),
        resumable: false,
        can_branch: false,
        pi_wired: false,
        native_memory: settings.native_memory,
        since: std::time::Instant::now(),
    };
    spawn(shared, &harness, session, feed);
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

/// Starts a fake process through the production launch settings, returning its
/// Session and the settings whose token, index and gate it uses.
async fn launched(fixture: &Fixture) -> (SessionId, SpawnSettings) {
    let shared = &fixture.shared;
    let id = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let settings = crate::sessions::launch::settings(
        shared,
        fixture.workspace,
        crate::sessions::launch::Launch {
            model: Some("remembers".to_owned()),
            control: Some(crate::control::launch::Caller {
                session: id,
                harness: HarnessId::Fake,
                lineage: Lineage::ROOT,
            }),
            ..Default::default()
        },
    )
    .unwrap();
    run(fixture, id, &settings).await;
    (id, settings)
}

/// The origin of the one Project, as the app's subscription has it.
fn published_origin(fixture: &Fixture) -> Option<String> {
    let (frames, _received) = tokio::sync::mpsc::channel(8);
    let outbox = Outbox::new(ConnectionId(7), frames);
    let (projects, _, _) = fixture
        .shared
        .live
        .hub
        .subscribe_summaries(Subscriber::new(RequestId(1), outbox));
    projects.into_iter().find_map(|project| project.origin)
}

/// A page that is open follows a clone's first `origin`: the Project is
/// published again where the daemon resolves its memories' place.
#[tokio::test]
async fn a_first_origin_publishes_the_project_again() {
    let (fixture, _journal) = daemon().await;
    assert_eq!(published_origin(&fixture), None);
    let added = std::process::Command::new("git")
        .args([
            "remote",
            "add",
            "origin",
            "https://example.com/acme/shop.git",
        ])
        .current_dir(&fixture.worktree)
        .status()
        .unwrap();
    assert!(added.success());

    memory::place_of(&fixture.shared, fixture.workspace).unwrap();

    assert_eq!(
        published_origin(&fixture).as_deref(),
        Some("example.com/acme/shop")
    );
}

/// The stored switch controls the advertised tools, first-turn index, reminder
/// and native-memory write refusal through a real launch on the fake Harness.
#[tokio::test]
async fn the_shared_memory_setting_switches_the_whole_launch_together() {
    let (fixture, journal) = daemon().await;
    crate::control::server::started(&fixture.shared);
    fixture.mode(PermissionMode::WorkspaceTrusted);
    for enabled in [true, false] {
        memory::switch::set(&fixture.shared, enabled).unwrap();
        let (session, settings) = launched(&fixture).await;
        assert_eq!(settings.native_memory, !enabled);
        let token = settings
            .environment
            .iter()
            .rev()
            .find_map(|(name, value)| {
                (name == crate::control::launch::TOKEN)
                    .then_some(value.as_ref())
                    .flatten()
            })
            .unwrap();
        let origin = crate::control::server::registry(&fixture.shared)
            .resolve(token.to_str().unwrap())
            .unwrap();
        let endpoint = crate::control::server::endpoint(&fixture.shared).unwrap();
        let tools = ensemblr_control::server::tool_list(
            &endpoint.dispatch.audience(&origin),
            origin.spelling,
        );
        for name in [
            "ensemblr_save_memory",
            "ensemblr_recall_memory",
            "ensemblr_delete_memory",
        ] {
            assert_eq!(
                tools.iter().any(|tool| tool["name"] == name),
                enabled,
                "{name}"
            );
        }
        let texts = turns(&fixture, &journal, session, &["one"]).await;
        assert_eq!(indexed(&texts), [enabled]);
        assert_eq!(texts[0].contains(REMINDER), enabled);
        tokio::time::timeout(crate::PATIENCE, async {
            loop {
                let feed = fixture.shared.live.hub.session(session).unwrap();
                if feed.summary().state == SessionState::Idle {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        let Response::Timeline { page } = crate::sessions::timeline::read(
            &fixture.shared,
            session,
            crate::sessions::timeline::Page::Latest,
            100,
        )
        .await
        .unwrap() else {
            panic!("no timeline")
        };
        let refused = page.entries.iter().any(|entry| {
            matches!(
                entry.kind,
                EntryKind::ToolRefused {
                    reason: RefuseReason::HarnessMemory,
                    ..
                }
            )
        });
        assert_eq!(refused, enabled, "{:?}", page.entries);
        assert_eq!(
            page.entries.iter().any(|entry| matches!(
                entry.kind,
                EntryKind::ToolResult {
                    is_error: false,
                    ..
                }
            )),
            !enabled
        );
    }
}

/// A sent clear command owes the next ordinary turn an index again, while
/// native-memory launches remain without an index or reminder.
#[tokio::test]
async fn a_clear_has_the_index_told_again() {
    let (fixture, journal) = daemon().await;
    for native_memory in [false, true] {
        let session = running(
            &fixture,
            Start {
                native_memory,
                memory: if native_memory {
                    MemoryUse::Off
                } else {
                    MemoryUse::Everywhere
                },
                ..Start::default()
            },
        )
        .await;
        let texts = turns(
            &fixture,
            &journal,
            session,
            &["one", "two", "/clear", "/probe", "three", "four"],
        )
        .await;
        assert_eq!(texts[2], "/clear");
        assert!(texts[3].starts_with("/probe"));
        assert_eq!(
            indexed(&texts),
            if native_memory {
                [false, false, false, false, false, false]
            } else {
                [true, false, false, false, true, false]
            }
        );
    }
}
