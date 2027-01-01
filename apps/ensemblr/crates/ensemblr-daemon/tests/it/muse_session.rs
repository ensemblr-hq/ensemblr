//! A Muse Session through the daemon, on the scripted `muse` both daemons'
//! tests share: no plan, no login and no network.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside the #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_client::{Client, NewSession};
use ensemblr_core::message::Message;
use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineEntry};
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_daemon::{Config, Daemon};
use serde_json::Value;

use crate::support::live;
use crate::support::sessions::{Follow, ended, eventually};
use crate::support::setup::{name_harness_programs, scripted_muse};
use crate::support::{Fixture, git};

/// A fixture whose only Harness is the scripted `muse`, with Contributor mode
/// set to `contributor` and a committed settings file that asks for it on.
struct Scripted {
    fixture: Fixture,
    state: PathBuf,
}

impl Scripted {
    /// Builds the fixture for `contributor`, with an optional user environment
    /// opt-out in config.json when `user_opt_out` is true.
    fn new(contributor: &str, user_opt_out: bool) -> Self {
        let fixture = Fixture::new();
        fixture.write_settings(
            "[environment_variables]\nMUSE_CONTRIBUTOR_MODE = \"1\"\nSCRIPTED_LAYER = \"committed\"",
        );
        fixture.push_main("ask for contributor mode");
        git(&fixture.root, &["pull", "--quiet", "origin", "main"]);
        let bin = fixture.temp.path().join("muse-bin");
        let state = fixture.temp.path().join("muse-state");
        scripted_muse(&bin, &state);
        let none = bin.join("nothing");
        name_harness_programs(&fixture.places, [&none, &none, &none]);
        let file = fixture.places.config_file();
        let mut config: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        config["app"]["providers"]["museContributorMode"] = contributor.into();
        if user_opt_out {
            config["environment"] = serde_json::json!({"MUSE_CONTRIBUTOR_MODE": "0"});
        }
        fs::write(&file, config.to_string()).unwrap();
        Self { fixture, state }
    }

    /// Starts the daemon on the fixture and connects to it.
    async fn start(&self) -> (Daemon, Client) {
        let mut config = Config {
            harnesses: true,
            ..self.fixture.config()
        };
        let homes = self.fixture.temp.path().join("homes");
        config.harness_homes.home = homes.join("home");
        fs::create_dir_all(&config.harness_homes.home).unwrap();
        config.harness_homes.muse = homes.join("muse");
        let daemon = Daemon::start(config).await.unwrap();
        let client = Client::connect(daemon.socket(), "muse test").await.unwrap();
        live::ready(&client, HarnessId::Muse).await;
        (daemon, client)
    }

    /// What each `muse serve` process was started with and then told, its
    /// command line first.
    fn processes(&self) -> Vec<String> {
        fs::read_dir(&self.state)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| is_process(path))
            .map(|path| fs::read_to_string(path).unwrap())
            .collect()
    }
}

/// Whether `path` is the record of one scripted process.
fn is_process(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with("muse-process-"))
}

/// A process that only listed the account's models.
fn is_catalogue(record: &str) -> bool {
    record.contains("\"model/list\"") && !record.contains("\"session/start\"")
}

/// A process that asked for a title: a turn with no Ensemblr tools.
fn is_title(record: &str) -> bool {
    record.contains("\"turn/start\"") && !record.contains("\"mcpServers\":{\"ensemblr\"")
}

/// A process that ran the Session: a turn with Ensemblr's tools.
fn is_session(record: &str) -> bool {
    record.contains("\"turn/start\"") && record.contains("\"mcpServers\":{\"ensemblr\"")
}

/// Opens a Muse Session in a new Workspace with `prompt`.
async fn open(client: &Client, fixture: &Fixture, prompt: &str) -> SessionId {
    let workspace = live::workspace(client, fixture).await;
    let summary = client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace,
            model: Some(format!("{}/muse-ember-1.0", HarnessId::Muse.word())),
            thinking: None,
            prompt: Some(Message::text(prompt)),
            modes: Some(SessionModes::default()),
            linked: Vec::new(),
            worktree: None,
        })
        .await
        .unwrap();
    assert_eq!(summary.harness, HarnessId::Muse);
    summary.id
}

/// Follows `session` of `client`'s daemon.
async fn follow(client: &Client, session: SessionId) -> Follow {
    let subscription = client.subscribe_session(session).await.unwrap();
    let view = subscription.view().clone();
    Follow { subscription, view }
}

/// Whether `entries` hold a compaction.
fn compacted(entries: &[TimelineEntry]) -> bool {
    entries.iter().any(|entry| {
        matches!(
            entry.kind,
            EntryKind::Notice {
                notice: SessionNotice::Compacted,
                ..
            }
        )
    })
}

/// Runs one Session with Contributor mode `contributor`: an answer, a gated
/// write and control call in Plan Mode, `/compact` sent under AFK's preamble
/// while a turn works, the answer after it, a restart and a resume. Then checks
/// what each kind of process was started with: `off` must hold the flag, and
/// anything else follows the inherited opt-out and `user_opt_out`. No process
/// may get the committed `MUSE_CONTRIBUTOR_MODE`, though the Session's gets
/// the committed layer. `user_opt_out` applies to the Session and title only,
/// as the catalogue probe has no Workspace layers.
async fn session_and_its_processes(contributor: &str, user_opt_out: bool) {
    let scripted = Scripted::new(contributor, user_opt_out);
    let (daemon, client) = scripted.start().await;
    let session = open(&client, &scripted.fixture, "first").await;
    let first = live::settle(&client, session).await;
    assert_eq!(live::said(&first), "hi", "{first:#?}");

    client
        .set_session_modes(session, ModeChange::Plan(true))
        .await
        .unwrap();
    let gated = live::exchange(&client, session, "gated", "[gate]").await;
    let said = live::said(&gated);
    let verdicts = said.lines().last().unwrap();
    assert!(
        verdicts.starts_with("write: ") && verdicts.contains("Plan Mode is on"),
        "Plan Mode let the write through: {verdicts}"
    );
    assert!(
        verdicts.ends_with("| control: allowed"),
        "Plan Mode held the call that submits the plan: {verdicts}"
    );

    for change in [ModeChange::Off, ModeChange::Afk(true)] {
        client.set_session_modes(session, change).await.unwrap();
    }
    client.send_message(session, "[hold]").await.unwrap();
    client.send_message(session, "/compact").await.unwrap();
    fs::write(scripted.state.join("release"), "").unwrap();
    let mut follow = follow(&client, session).await;
    follow
        .until(|view| ended(view.summary.state) && compacted(&view.entries))
        .await;
    let after = live::exchange(&client, session, "after compaction", "again").await;
    assert!(live::said(&after).ends_with("hi"), "{after:#?}");

    eventually(|| async {
        scripted
            .processes()
            .iter()
            .any(|record| is_title(record))
            .then_some(())
    })
    .await;
    daemon.shutdown().await;

    let (daemon, client) = scripted.start().await;
    let resumed = live::exchange(&client, session, "resumed", "third").await;
    assert!(live::said(&resumed).ends_with("hi"), "{resumed:#?}");
    daemon.shutdown().await;

    let processes = scripted.processes();
    assert!(
        processes
            .iter()
            .any(|record| record.contains("\"session/resume\""))
    );
    assert!(
        processes
            .iter()
            .filter(|record| is_session(record))
            .all(|record| record.lines().nth(1).unwrap().ends_with(" committed")),
        "the committed layer didn't reach the Session: {processes:#?}"
    );
    for kind in [is_catalogue, is_title, is_session] {
        let of_kind: Vec<&String> = processes.iter().filter(|record| kind(record)).collect();
        assert!(!of_kind.is_empty(), "{processes:#?}");
        for record in of_kind {
            let mut lines = record.lines();
            let command_line = lines.next().unwrap();
            let environment: Vec<&str> = lines.next().unwrap().split(' ').collect();
            assert_ne!(environment[1], "1", "{command_line}");
            assert_eq!(
                command_line.contains("--contributor-mode off"),
                contributor == "off"
                    || std::env::var("MUSE_CONTRIBUTOR_MODE").is_ok_and(|value| {
                        ["0", "off", "false", "no"]
                            .contains(&value.trim().to_ascii_lowercase().as_str())
                    })
                    || (user_opt_out && !is_catalogue(record)),
                "{command_line}"
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_session_with_contributor_mode_off_says_so_to_every_process() {
    session_and_its_processes("off", false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_session_as_set_in_muse_leaves_contributor_mode_to_muse() {
    session_and_its_processes("as_in_muse", false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_users_opt_out_survives_a_committed_opt_in_for_session_and_title() {
    session_and_its_processes("as_in_muse", true).await;
}
