//! A finished child sent a follow-up. `muse` 1.5.5 accepts
//! `subagent_send_message` with its default mode and starts no second run, so
//! the child asks for no command, ends once and stays ended. A failure here
//! means a finished child can run again, and the driver, which closes a child
//! for good, has to reopen it. The installed `muse` runs against a fake model
//! on loopback, on a scratch machine. `MUSE_CLI_TESTS=1` runs it, and
//! `--no-capture` shows the identities `muse` used.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the #[test] functions fail the test when muse misbehaves"
)]

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_harness::{Backend, Event, PermissionDecision, Session, SessionStart, SpawnSettings};
use ensemblr_muse::{Muse, MuseBackend, MuseSession};
use serde_json::{Value, json};
use tokio::time::{Instant, timeout};

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/scratch.rs"]
mod scratch;

use fake_model::{CHILD_OBJECTIVE, FakeModel, PROMPT, call};
use scratch::{Scratch, cli_tests, muse_program};

/// Guards against a hang.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the session must be silent before a turn counts as settled: past
/// the driver's slowest child poll.
const QUIET: Duration = Duration::from_secs(8);

/// Passes `muse`'s output through and records, of item, turn and hook frames
/// and of history pages holding them, only the named identity fields. No frame
/// is written as it came, so an account reply can't reach the record.
const RECORDER: &str = r#"#!/usr/bin/env python3
import json, subprocess, sys

REAL, RECORD = sys.argv[1], sys.argv[2]
FRAMES = ("item/", "turn/", "hook/")
FIELDS = ("kind", "tool", "itemId", "turnId", "revision", "status", "controlStatus",
          "resultStatus", "subagentId", "childSessionId", "attemptId", "taskId", "sessionId")


def pick(value):
    """Takes value, any JSON value; returns its FIELDS that hold a string or number."""
    if not isinstance(value, dict):
        return {}
    return {n: value[n] for n in FIELDS if isinstance(value.get(n), (str, int))}


def identity(frame):
    """Takes frame, a parsed message; returns its method and identities, or None outside FRAMES."""
    method = frame.get("method") if isinstance(frame, dict) else None
    if not isinstance(method, str) or not method.startswith(FRAMES):
        return None
    params = frame.get("params") or {}
    return {"method": method, **pick(params), **pick(params.get("turn")), **pick(params.get("item"))}


child = subprocess.Popen([REAL, *sys.argv[3:]], stdout=subprocess.PIPE)
with open(RECORD, "a") as record:
    for line in child.stdout:
        sys.stdout.buffer.write(line)
        sys.stdout.buffer.flush()
        try:
            frame = json.loads(line)
            result = frame.get("result")
            events = result.get("events") if isinstance(result, dict) else None
            for one in events if isinstance(events, list) else [frame]:
                found = identity(one)
                if found:
                    record.write(json.dumps(found, sort_keys=True) + "\n")
            record.flush()
        except (ValueError, AttributeError):
            print("Could not record a Muse identity frame", file=sys.stderr)
sys.exit(child.wait())
"#;

/// Writes a `muse` under `scratch` that records identities into `record` through [`RECORDER`].
///
/// Returns its path.
fn recording_muse(scratch: &Scratch, record: &Path) -> PathBuf {
    let executable = |relative: &str, text: &str| {
        scratch.write(relative, text);
        let path = scratch.path(relative);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("an executable");
        path
    };
    let recorder = executable("bin/record.py", RECORDER);
    executable(
        "bin/muse",
        &format!(
            "#!/bin/sh\nexec '{}' '{}' '{}' \"$@\"\n",
            recorder.display(),
            muse_program().display(),
            record.display()
        ),
    )
}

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

/// Takes the recorded identities `found` and returns the root session's id,
/// the one that sent the follow-up, or null when none did.
fn root_of(found: &[Value]) -> &Value {
    found
        .iter()
        .find(|one| one["tool"] == "subagent_send_message")
        .map_or(&Value::Null, |one| &one["sessionId"])
}

#[tokio::test]
async fn a_finished_childs_default_followup_does_not_restart_it() {
    if !cli_tests() {
        return;
    }
    let model = FakeModel::start().unwrap();
    let scratch = Scratch::new(&model.base_url());
    let record = scratch.path("identities.jsonl");
    let mut settings = SpawnSettings::new(scratch.repo());
    settings.environment = scratch.environment();
    settings.state_directory = Some(scratch.private_data());
    let mut session = MuseBackend::new(
        Muse::new(recording_muse(&scratch, &record)),
        scratch.private_data(),
    )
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

    let found: BTreeSet<String> = fs::read_to_string(&record)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    for line in &found {
        println!("ID {line}");
    }
    let found: Vec<Value> = found
        .iter()
        .map(|line| serde_json::from_str(line).expect("a recorded identity"))
        .collect();
    let child_turns: BTreeSet<&str> = found
        .iter()
        .filter(|one| one["method"] == "turn/started" && one["sessionId"] != *root_of(&found))
        .filter_map(|one| one["turnId"].as_str())
        .collect();

    assert!(
        scratch.repo().join("first").exists(),
        "the first command ran"
    );
    assert!(
        found
            .iter()
            .any(|one| one["tool"] == "subagent_send_message"
                && one["method"] == "item/completed"
                && one["status"] == "completed"),
        "the follow-up wasn't sent: {found:#?}"
    );
    assert_eq!(child_turns.len(), 1, "the child ran again: {found:#?}");
    assert!(
        !second
            .iter()
            .any(|line| line.starts_with("background") || line.starts_with("ask agent=Some")),
        "the finished child did something: {second:#?}"
    );
    assert!(!scratch.repo().join("second").exists());
}
