//! A finished child sent a follow-up. `muse` 1.5.5 refuses
//! `subagent_send_message` with its default mode as `terminal`, so the child
//! asks for no command, ends once and stays ended. A failure here
//! means a finished child can run again, and the driver, which closes a child
//! for good, has to reopen it. The installed `muse` runs against a fake model
//! on loopback, on a scratch machine. `MUSE_CLI_TESTS=1` runs it.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the #[test] functions fail the test when muse misbehaves"
)]

use std::time::Duration;

use ensemblr_harness::{Backend, Event, PermissionDecision, Session, SessionStart, SpawnSettings};
use ensemblr_muse::{Muse, MuseBackend, MuseSession};
use serde_json::{Value, json};
use tokio::time::{Instant, timeout};

#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "support/fake_model.rs"]
mod fake_model;
#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "support/scratch.rs"]
mod scratch;

use fake_model::{CHILD_OBJECTIVE, FakeModel, PROMPT, call};
use scratch::{Scratch, cli_tests, muse_program};

/// Guards against a hang.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the session must be silent before a turn counts as settled: past
/// the driver's slowest child poll.
const QUIET: Duration = Duration::from_secs(8);

/// Sends the scripted prompt and allows every call until the root turn has
/// ended and `session` has been silent for [`QUIET`], or [`PATIENCE`] is over.
///
/// Returns one line per permission request, background event and result.
async fn turn(session: &mut MuseSession) -> Vec<String> {
    session.send_user_message(PROMPT).await.expect("a turn");
    let mut seen = Vec::new();
    let mut ended = false;
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        let Ok(event) = timeout(QUIET, session.next_event()).await else {
            if ended {
                break;
            }
            continue;
        };
        match event.expect("muse is running") {
            Event::PermissionRequest(request) => {
                seen.push(format!(
                    "ask agent={:?} input={}",
                    request.agent_id, request.input
                ));
                session
                    .answer_permission(&request.id, PermissionDecision::allow())
                    .await
                    .expect("the answer is taken");
            }
            Event::Background(background) => seen.push(format!("background {background:?}")),
            Event::Result(_) => {
                ended = true;
                seen.push("result".to_owned());
            }
            _ => {}
        }
    }
    seen
}

#[tokio::test]
async fn a_finished_childs_default_followup_does_not_restart_it() {
    if !cli_tests() {
        return;
    }
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    let mut settings = SpawnSettings::new(scratch.repo());
    settings.environment = scratch.environment();
    settings.state_directory = Some(scratch.private_data());
    let mut session = MuseBackend::new(Muse::new(muse_program()), scratch.private_data())
        .start(&settings, SessionStart::new_session())
        .await
        .expect("the driver starts a session");

    let bash = |command: &str| call("bash", json!({"command": command, "description": "d"}));
    let wait = |id: &str| {
        call(
            "subagent_wait",
            json!({"command_id": id, "timeout_ms": 30000}),
        )
    };
    model.child_script([bash("touch first")]);
    model.script([
        call(
            "subagent_spawn",
            json!({"command_id": "c1", "role": "worker",
                   "objective": format!("{CHILD_OBJECTIVE} run it")}),
        ),
        wait("c2"),
    ]);
    let first = turn(&mut session).await;
    println!("FIRST {first:#?}");
    assert_eq!(
        first
            .iter()
            .filter(|line| line.starts_with("background Ended"))
            .count(),
        1,
        "the first child must finish before the follow-up"
    );
    let spawned = model.output("subagent_id").expect("the spawn's result");
    println!("SPAWN {spawned}");
    let spawned: Value = serde_json::from_str(&spawned).expect("JSON");
    let subagent = spawned["subagent_id"].as_str().expect("a subagent id");

    model.child_script([bash("touch first"), bash("touch second")]);
    model.script([
        call(
            "subagent_send_message",
            json!({"command_id": "c3", "subagent_id": subagent,
                   "message": "Now run the next command."}),
        ),
        wait("c4"),
    ]);
    // shortcut: only the default mode is tried, add `mode` and `interrupt` cases if Ensemblr sends them
    let second = turn(&mut session).await;
    println!("SECOND {second:#?}");

    assert!(
        scratch.repo().join("first").exists(),
        "the first command ran"
    );
    assert!(
        model.output(r#""reason":"terminal""#).is_some(),
        "the follow-up wasn't refused: {second:#?}"
    );
    assert!(
        !second
            .iter()
            .any(|line| line.starts_with("background") || line.starts_with("ask agent=Some")),
        "the finished child did something: {second:#?}"
    );
    assert!(!scratch.repo().join("second").exists());
}
