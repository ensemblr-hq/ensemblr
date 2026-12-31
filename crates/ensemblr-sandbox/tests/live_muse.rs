//! A real `muse serve` starts inside a Sandboxed Muse Task's sandbox: with the
//! user's sign-in it answers `account/read` and `model/list`, and with a
//! throwaway home and a model that is never called it starts a session beside
//! hidden Project hooks. The proof that the reach it is given is enough for
//! Muse. No turn runs, so nothing is spent, and nothing about the account is
//! printed.
//!
//! It uses the installed `muse`, and the first test the real home directory,
//! so it only runs with `CONCIERGE_LIVE_MUSE=1`, and checking and CI never run
//! it. Without that variable, `muse`, or a sandbox on this machine it skips.
//!
//! ```text
//! CONCIERGE_LIVE_MUSE=1 cargo nextest run -p ensemblr-sandbox --test live_muse --no-capture
//! ```
#![expect(clippy::unwrap_used, reason = "a broken fixture fails the test")]

mod support;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ensemblr_base::{AccessLevel, Harness};
use ensemblr_sandbox::{Config, Places, Reach, Sandbox, candidates};
use serde_json::{Value, json};
use support::{found, stop};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::time::timeout;

const INIT: &str = env!("CARGO_BIN_EXE_concierge-sandbox-init");

/// How long Muse gets to answer every request.
const ANSWER: Duration = Duration::from_secs(60);

/// A configuration that names a model on a port nothing listens on, signed in
/// by a command that prints a fixed word.
const FAKE_SETTINGS: &str = r#"{"schema_version": 1, "provider": "meta", "model": "muse-spark-1.3",
    "endpoint_transport": {"base_url": "http://127.0.0.1:9/v1", "auth": "command",
        "bearer_command": ["echo", "fake-local-only"]},
    "model_catalog": [{"provider_id": "meta", "profile_id": "tbh", "model_id": "muse-spark-1.3",
        "context_limit": 200000, "is_default": true}],
    "telemetry": {"enabled": false}, "contributor_mode_enabled": false}"#;

/// The installed `muse` and a sandbox, or `None`, said why, to skip.
async fn live() -> Option<(PathBuf, Sandbox)> {
    if env::var_os("CONCIERGE_LIVE_MUSE").is_none() {
        eprintln!("skipping: CONCIERGE_LIVE_MUSE isn't set");
        return None;
    }
    let Some(muse) = found("muse") else {
        eprintln!("skipping: no `muse` on PATH");
        return None;
    };
    let path = env::var_os("PATH").unwrap_or_default();
    match Sandbox::probe(candidates(&[path.as_os_str()]), INIT.into()).await {
        Ok(sandbox) => Some((muse, sandbox)),
        Err(unavailable) => {
            eprintln!("skipping: {unavailable}");
            None
        }
    }
}

/// The places of a Muse Task in `home` whose daemon data is `root`, with its
/// Scratch and data folder made, working in `project` or else the Scratch.
fn places(home: PathBuf, root: &Path, muse: &Path, project: Option<PathBuf>) -> Places {
    let scratch = root.join("scratch");
    let data = root.join("muse/me");
    fs::create_dir_all(&scratch).unwrap();
    fs::create_dir_all(&data).unwrap();
    let path = env::var_os("PATH").unwrap_or_default();
    Places {
        home,
        harness: Harness::Muse,
        claude_home: None,
        codex_home: None,
        codex_state: None,
        pi_home: None,
        muse_config: None,
        muse_user_data: None,
        muse_data: Some(data),
        pi_session: None,
        pi_extension: None,
        memory: None,
        skills: None,
        scratch: scratch.clone(),
        working_directory: project.clone().unwrap_or(scratch),
        project,
        folders: Vec::new(),
        read_only: Vec::new(),
        mandatory_read_only: Vec::new(),
        private: vec![root.to_owned()],
        programs: env::split_paths(&path).collect(),
        harness_program: Some(muse.to_owned()),
        session: None,
        earlier: Vec::new(),
    }
}

/// Runs `muse serve` as the daemon does, sandboxed for `places` with `home`
/// as its `HOME`, sends it each of `requests` in turn and returns the answers.
/// Panics with Muse's error lines, those naming an address left out, when one
/// doesn't come.
async fn ask(
    sandbox: &Sandbox,
    muse: &Path,
    session: PathBuf,
    places: &Places,
    requests: &[(&str, Value)],
) -> Vec<Value> {
    let reach = Reach::new(AccessLevel::Sandboxed, places, &Config::default()).unwrap();
    let prepared = sandbox
        .prepare(&reach, session, &places.working_directory)
        .await
        .unwrap();
    let mut child = Command::new(prepared.program())
        .args(prepared.arguments())
        .arg(muse)
        .args(["serve", "--disable-sandbox", "--trust-workspace"])
        .args(["-c", "contributor_mode_enabled=false"])
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", &places.home)
        .env("XDG_DATA_HOME", places.muse_data.as_ref().unwrap())
        .env("MUSE_NO_AUTO_UPDATE", "1")
        .env("MUSE_DISABLE_APPROVAL_JUDGE", "1")
        .envs(prepared.environment().iter().map(|(n, v)| (n, v)))
        .current_dir(&places.working_directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let initialize = json!({
        "clientInfo": {"name": "concierge_live", "version": "0"},
        "capabilities": {"requestedCapabilities": [], "experimentalApi": true},
    });

    let answered = timeout(ANSWER, async {
        let mut answers = Vec::new();
        let all = std::iter::once(("initialize", initialize)).chain(requests.iter().cloned());
        for (id, (method, params)) in all.enumerate() {
            let mut sent =
                json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
            sent.push('\n');
            if id == 1 {
                sent.insert_str(
                    0,
                    "{\"jsonrpc\":\"2.0\",\"method\":\"initialized\",\"params\":{}}\n",
                );
            }
            stdin.write_all(sent.as_bytes()).await.unwrap();
            loop {
                let line = lines.next_line().await.unwrap()?;
                let Ok(message) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if message["id"] == id && message.get("method").is_none() {
                    answers.push(message);
                    break;
                }
            }
        }
        assert!(answers[0].get("error").is_none(), "{}", answers[0]["error"]);
        Some(answers.split_off(1))
    })
    .await;

    let stderr = stop(&mut child).await;
    let safe: Vec<&str> = stderr.lines().filter(|line| !line.contains('@')).collect();
    match answered {
        Ok(Some(answers)) => answers,
        other => panic!("muse answered {other:?}; stderr:\n{}", safe.join("\n")),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn muse_reads_its_sign_in_and_lists_its_models_inside_a_sandboxed_muse_task() {
    let Some((muse, sandbox)) = live().await else {
        return;
    };
    let home = PathBuf::from(env::var_os("HOME").unwrap());
    let root = tempfile::tempdir().unwrap();
    let data = fs::canonicalize(root.path()).unwrap().join("daemon");
    let places = places(home, &data, &muse, None);

    let answers = ask(
        &sandbox,
        &muse,
        root.path().join("session"),
        &places,
        &[("account/read", json!({})), ("model/list", json!({}))],
    )
    .await;

    let state = answers[0]["result"]["state"].as_str();
    assert!(
        state.is_some_and(|state| state != "loggedOut"),
        "account/read says {state:?}"
    );
    let models = answers[1]["result"]["models"].as_array().map(Vec::len);
    assert!(
        models.is_some_and(|count| count > 0),
        "model/list: {models:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn muse_starts_a_session_beside_hidden_project_hooks() {
    let Some((muse, sandbox)) = live().await else {
        return;
    };
    for hooks in [Some("{}"), None] {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        let home = base.join("home");
        let project = home.join("project");
        fs::create_dir_all(home.join(".config/muse")).unwrap();
        fs::create_dir_all(&project).unwrap();
        fs::write(home.join(".config/muse/settings.json"), FAKE_SETTINGS).unwrap();
        if let Some(hooks) = hooks {
            fs::create_dir_all(project.join(".muse")).unwrap();
            fs::write(project.join(".muse/hooks.json"), hooks).unwrap();
        }
        let places = places(home, &base.join("daemon"), &muse, Some(project.clone()));
        let start = json!({
            "commandId": "01920000-0000-7000-8000-000000000001",
            "approvalMode": "allowAll",
            "workspaceRoot": project,
        });

        let answers = ask(
            &sandbox,
            &muse,
            base.join("session"),
            &places,
            &[("session/start", start)],
        )
        .await;

        assert!(
            answers[0].get("error").is_none(),
            "session/start with hooks {hooks:?}: {}",
            answers[0]["error"]
        );
    }
}
