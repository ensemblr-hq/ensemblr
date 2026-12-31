//! A real `pi --mode rpc` starts inside a Sandboxed Pi Task's sandbox, as
//! the daemon starts it, and answers: the proof that the reach it is given
//! (ADR 0089) is enough for Pi to run with its home read-only, load
//! Concierge's extension from a directory the Task can't see, list its
//! models and answer a prompt through the proxy and keep
//! its session in the Task's own directory.
//!
//! Pi must not inherit nextest's synthetic `CFProcessPath`: Node's
//! process-title setter crashes in CoreFoundation with that nonexistent
//! bundle path. Removing it changes no sandbox permission.
//!
//! It uses the installed `pi` and the real home directory, so it only runs
//! with `CONCIERGE_LIVE_PI=1`, and checking and CI never run it. Without
//! that variable, `pi`, or a sandbox on this machine it skips. The prompt goes
//! to `CONCIERGE_LIVE_PI_MODEL`, or `openai-codex/gpt-6-luna` without it.
//!
//! ```text
//! CONCIERGE_LIVE_PI=1 \
//!   cargo nextest run -p ensemblr-sandbox --test live_pi --no-capture
//! ```
#![expect(clippy::unwrap_used, reason = "a broken fixture fails the test")]

mod support;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ensemblr_base::{AccessLevel, Harness};
use ensemblr_sandbox::{Config, Places, Reach, Sandbox, candidates};
use serde_json::{Value, json};
use support::{found, stop};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{ChildStdout, Command};

const INIT: &str = env!("CARGO_BIN_EXE_concierge-sandbox-init");

/// How long Pi gets to answer everything.
const ANSWER: Duration = Duration::from_secs(120);

/// A stand-in for Concierge's extension: it registers a command, so Pi
/// lists it only if it could load the file.
const EXTENSION: &str = r#"export default function (pi) {
  pi.registerCommand("concierge-live", {
    description: "Concierge's live test",
    handler: async () => {},
  });
}
"#;

/// A session id shaped as Pi's own are.
fn session_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!(
        "{:08x}-0000-4000-8000-{:012x}",
        std::process::id(),
        nanos & 0xffff_ffff_ffff
    )
}

/// Removes the Task's session directory from Pi's home, however the test
/// ends.
struct Remove(PathBuf);

impl Drop for Remove {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every message Pi writes until the response to `command` or the end of
/// the agent's run (`agent_end`), whichever `until` names, and whether it
/// came within [`ANSWER`].
async fn read_until(lines: &mut Lines<BufReader<ChildStdout>>, until: &str) -> (Vec<Value>, bool) {
    let mut seen = Vec::new();
    let deadline = tokio::time::Instant::now() + ANSWER;
    while let Ok(Ok(Some(line))) = tokio::time::timeout_at(deadline, lines.next_line()).await {
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let done = message["type"] == until
            || (message["type"] == "response" && message["command"] == until);
        seen.push(message);
        if done {
            return (seen, true);
        }
    }
    (seen, false)
}

/// The places of a Sandboxed Pi Task whose session is `id`, with its
/// Scratch and the daemon's data directory in `root`, made as the daemon
/// makes them: the Task's session directory in Pi's home, and the extension
/// in the data directory.
fn places(root: &Path, id: &str) -> Places {
    let home = PathBuf::from(env::var_os("HOME").unwrap());
    let pi_home = env::var_os("PI_CODING_AGENT_DIR").map(PathBuf::from);
    let session = pi_home
        .clone()
        .unwrap_or_else(|| home.join(".pi/agent"))
        .join(format!("sessions/concierge-{id}"));
    fs::create_dir_all(&session).unwrap();
    let scratch = root.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    let data = root.join("data");
    let extension = data.join("pi/concierge.ts");
    fs::create_dir_all(extension.parent().unwrap()).unwrap();
    fs::write(&extension, EXTENSION).unwrap();
    Places {
        home,
        harness: Harness::Pi,
        claude_home: None,
        codex_home: None,
        codex_state: None,
        pi_home,
        muse_config: None,
        muse_user_data: None,
        muse_data: None,
        pi_session: Some(session),
        pi_extension: Some(extension),
        memory: None,
        skills: None,
        scratch: scratch.clone(),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        mandatory_read_only: Vec::new(),
        private: vec![data],
        programs: env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect(),
        harness_program: None,
        working_directory: scratch,
        session: None,
        earlier: Vec::new(),
    }
}

/// Starts the installed Pi with the real sign-in inside a Sandboxed Task,
/// and checks its RPC responses and saved session. Takes no arguments.
#[tokio::test(flavor = "multi_thread")]
async fn pi_answers_inside_a_sandboxed_pi_task() {
    if env::var_os("CONCIERGE_LIVE_PI").is_none() {
        eprintln!("skipping: CONCIERGE_LIVE_PI isn't set");
        return;
    }
    let Some(pi) = found("pi") else {
        eprintln!("skipping: no `pi` on PATH");
        return;
    };
    let path = env::var_os("PATH").unwrap_or_default();
    let sandbox = match Sandbox::probe(candidates(&[path.as_os_str()]), INIT.into()).await {
        Ok(sandbox) => sandbox,
        Err(unavailable) => {
            eprintln!("skipping: {unavailable}");
            return;
        }
    };

    let id = session_id();
    let root = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(root.path()).unwrap();
    let places = Places {
        harness_program: Some(pi.clone()),
        ..places(&root, &id)
    };
    let _remove = Remove(places.pi_session.clone().unwrap());
    let (session, extension, scratch) = (
        places.pi_session.clone().unwrap(),
        places.pi_extension.clone().unwrap(),
        places.scratch.clone(),
    );
    let reach = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();
    let prepared = sandbox
        .prepare(&reach, root.join("session"), &scratch)
        .await
        .unwrap();

    let model = ensemblr_pi::live_test_model(env::var("CONCIERGE_LIVE_PI_MODEL").ok());
    let mut command = Command::new(prepared.program());
    command
        .args(prepared.arguments())
        .arg(&pi)
        .args(["--mode", "rpc", "-e"])
        .arg(&extension)
        .arg("--session-dir")
        .arg(&session)
        .args(["--session-id", &id]);
    command.args(["--model", &model, "--thinking", "low"]);
    let mut child = command
        .envs(prepared.environment().iter().map(|(n, v)| (n, v)))
        .env_remove("CFProcessPath")
        .current_dir(&scratch)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();

    let requests = [
        json!({"id": "1", "type": "get_state"}),
        json!({"id": "2", "type": "get_available_models"}),
        json!({"id": "3", "type": "get_commands"}),
        json!({"id": "4", "type": "prompt",
            "message": "Reply with the single word pong, and use no tools."}),
    ];
    for request in &requests {
        stdin
            .write_all(format!("{request}\n").as_bytes())
            .await
            .unwrap();
    }
    let (seen, finished) = read_until(&mut lines, "agent_end").await;

    let stderr = stop(&mut child).await;
    assert!(
        finished,
        "pi didn't finish within {ANSWER:?}: {seen:#?}\nstderr:\n{stderr}"
    );
    check(&seen, &session, &stderr);
    if !stderr.trim().is_empty() {
        eprintln!("pi's stderr:\n{stderr}");
    }
}

/// Checks `seen`, what Pi answered: its state names the Task's `session`
/// directory, it lists models and Concierge's command, it answered the prompt
/// and it wrote its session there. A failure quotes `stderr`.
fn check(seen: &[Value], session: &Path, stderr: &str) {
    let response = |command: &str| {
        seen.iter()
            .find(|message| message["type"] == "response" && message["command"] == command)
            .unwrap_or_else(|| panic!("no answer to {command} in {seen:#?}\nstderr:\n{stderr}"))
    };
    let state = response("get_state");
    assert_eq!(state["success"], true, "{state}\nstderr:\n{stderr}");
    let file = state["data"]["sessionFile"].as_str().unwrap_or_default();
    assert!(
        Path::new(file).starts_with(session),
        "the session is {file}"
    );
    let models = response("get_available_models");
    let count = models["data"]["models"].as_array().map_or(0, Vec::len);
    assert!(count > 0, "{models}\nstderr:\n{stderr}");
    let commands = response("get_commands");
    let names: Vec<&str> = commands["data"]["commands"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|command| command["name"].as_str())
        .collect();
    assert!(names.contains(&"concierge-live"), "{commands}");
    eprintln!("pi lists {count} models and the extension's command inside the sandbox");
    let answer = seen
        .iter()
        .rev()
        .find(|message| {
            message["type"] == "message_end" && message["message"]["role"] == "assistant"
        })
        .unwrap_or_else(|| panic!("no answer in {seen:#?}\nstderr:\n{stderr}"));
    let stop = answer["message"]["stopReason"].as_str().unwrap_or_default();
    assert!(
        !matches!(stop, "error" | "aborted"),
        "the prompt ended in {stop}: {answer}\nstderr:\n{stderr}"
    );
    assert!(
        fs::read_dir(session).unwrap().next().is_some(),
        "pi wrote no session file in {}",
        session.display()
    );
    eprintln!("pi answered the prompt: {}", answer["message"]["content"]);
}
