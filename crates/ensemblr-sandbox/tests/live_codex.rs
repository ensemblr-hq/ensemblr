//! A real `codex app-server` starts inside a Sandboxed Codex Task's sandbox
//! and answers `model/list`: the proof that the reach it is given (ADR 0087)
//! is enough for Codex to keep its databases and logs in the Task's own
//! state directory, as the daemon starts it, read its login and
//! configuration and reach `OpenAI`.
//!
//! It uses the installed, signed-in `codex` and the real home directory, so
//! it only runs with `CONCIERGE_LIVE_CODEX=1`, and checking and CI never run
//! it. Without that variable, `codex`, or a sandbox on this machine it skips.
//!
//! ```text
//! CONCIERGE_LIVE_CODEX=1 cargo nextest run -p ensemblr-sandbox --test live_codex --no-capture
//! ```
#![expect(clippy::unwrap_used, reason = "a broken fixture fails the test")]

use std::env;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ensemblr_base::{AccessLevel, Harness};
use ensemblr_sandbox::{Config, Places, Reach, Sandbox, candidates};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::time::timeout;

const INIT: &str = env!("CARGO_BIN_EXE_concierge-sandbox-init");

/// How long Codex gets to answer both requests.
const ANSWER: Duration = Duration::from_secs(60);

/// The first directory of `PATH` that holds `program`.
fn found(program: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|directory| directory.join(program))
        .find(|path| path.is_file())
}

/// The overrides that have Codex keep its databases and logs in `state`,
/// as the daemon starts it below Full access.
fn state_in(state: &Path) -> [String; 4] {
    [
        "-c".to_owned(),
        format!("sqlite_home={}", state.display()),
        "-c".to_owned(),
        format!("log_dir={}", state.join("log").display()),
    ]
}

/// Stops `child` and returns what it wrote to its standard error.
async fn stop(child: &mut Child) -> String {
    child.start_kill().unwrap();
    let mut text = String::new();
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let _ = timeout(Duration::from_secs(2), async {
        let mut line = String::new();
        while stderr.read_line(&mut line).await.unwrap_or(0) > 0 {
            text.push_str(&line);
            line.clear();
        }
    })
    .await;
    text
}

#[tokio::test(flavor = "multi_thread")]
async fn codex_app_server_lists_its_models_inside_a_sandboxed_codex_task() {
    if env::var_os("CONCIERGE_LIVE_CODEX").is_none() {
        eprintln!("skipping: CONCIERGE_LIVE_CODEX isn't set");
        return;
    }
    let Some(codex) = found("codex") else {
        eprintln!("skipping: no `codex` on PATH");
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

    let home = PathBuf::from(env::var_os("HOME").unwrap());
    let root = tempfile::tempdir().unwrap();
    let scratch = std::fs::canonicalize(root.path()).unwrap().join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    let state = std::fs::canonicalize(root.path()).unwrap().join("state");
    std::fs::create_dir_all(&state).unwrap();
    let places = Places {
        home,
        harness: Harness::Codex,
        codex_home: env::var_os("CODEX_HOME").map(PathBuf::from),
        codex_state: Some(state.clone()),
        pi_home: None,
        pi_session: None,
        pi_extension: None,
        memory: None,
        skills: None,
        scratch: scratch.clone(),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        mandatory_read_only: Vec::new(),
        private: Vec::new(),
        programs: env::split_paths(&path).collect(),
        working_directory: scratch.clone(),
        session: None,
        earlier: Vec::new(),
    };
    let reach = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();
    let prepared = sandbox
        .prepare(&reach, root.path().join("session"), &scratch)
        .await
        .unwrap();

    let mut child = Command::new(prepared.program())
        .args(prepared.arguments())
        .arg(&codex)
        .arg("app-server")
        .args(state_in(&state))
        .envs(prepared.environment().iter().map(|(n, v)| (n, v)))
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
        json!({"id": 1, "method": "initialize", "params": {
            "clientInfo": {"name": "concierge-live", "title": null, "version": "0"},
        }}),
        json!({"method": "initialized"}),
        json!({"id": 2, "method": "model/list", "params": {}}),
    ];
    for request in requests {
        stdin
            .write_all(format!("{request}\n").as_bytes())
            .await
            .unwrap();
    }

    let models = timeout(ANSWER, async {
        while let Some(line) = lines.next_line().await.unwrap() {
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if message["id"] == 2 {
                return message["result"]["data"].as_array().map(Vec::len);
            }
        }
        None
    })
    .await;

    let stderr = stop(&mut child).await;
    assert!(
        matches!(models, Ok(Some(count)) if count > 0),
        "model/list answered {models:?}; stderr:\n{stderr}"
    );
    eprintln!("model/list answered {models:?} inside the sandbox");
}
