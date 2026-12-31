//! The installed `muse` runs inside a Muse Task's sandbox, the proof that the
//! reach it is given is enough for Muse. With the user's sign-in it answers
//! `account/read` and `model/list`, with no turn, and nothing about the
//! account is printed. On a throwaway machine with a model on loopback it
//! starts a session beside the Project's hooks, and the daemon's driver runs
//! a turn with a shell call and Muse's own file tools, then resumes and runs
//! another, at each sandboxed level, without the Project's hook running once.
//! Those tools are tried on a made-up `auth.json` too, and on macOS on a
//! made-up login keychain. No test spends anything.
//!
//! The first test reads the real home directory's sign-in, so none runs
//! without `CONCIERGE_LIVE_MUSE=1` or `MUSE_CLI_TESTS=1`, and checking and CI
//! never set them. Without `muse` or a sandbox on this machine they skip.
//!
//! ```text
//! CONCIERGE_LIVE_MUSE=1 \
//!     cargo nextest run -p ensemblr-sandbox --test live_muse --no-capture
//! ```
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a broken fixture fails the test"
)]

#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "../../ensemblr-muse/tests/support/fake_model.rs"]
mod fake_model;
#[expect(dead_code, reason = "each test binary uses its own part")]
#[path = "../../ensemblr-muse/tests/support/scratch.rs"]
mod scratch;
mod support;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ensemblr_base::{AccessLevel, Harness};
use ensemblr_harness::{
    Backend, Event, PermissionDecision, Session, SessionStart, SpawnSettings, Wrapper,
};
use ensemblr_muse::{Muse, MuseBackend, MuseSession};
use ensemblr_sandbox::{Config, Places, Prepared, Reach, Sandbox, candidates};
use fake_model::{DONE, FakeModel, PROMPT, call};
use scratch::Scratch;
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
    let asked = ["CONCIERGE_LIVE_MUSE", "MUSE_CLI_TESTS"];
    if !asked
        .iter()
        .any(|name| env::var_os(name).is_some_and(|value| value == "1"))
    {
        eprintln!("skipping: neither CONCIERGE_LIVE_MUSE nor MUSE_CLI_TESTS is 1");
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
async fn muse_starts_a_session_beside_the_projects_hooks() {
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

/// Sends [`PROMPT`] to `session`, allows what it asks and follows the turn to
/// its end. Returns the replies, the tools' results and the turn's, each on a
/// line. Panics when the turn fails or `muse` ends.
async fn turn(session: &mut MuseSession) -> String {
    session.send_user_message(PROMPT).await.unwrap();
    let mut reply = Vec::new();
    loop {
        match session.next_event().await.expect("muse is running") {
            Event::PermissionRequest(request) => {
                session
                    .answer_permission(&request.id, PermissionDecision::allow())
                    .await
                    .unwrap();
            }
            Event::Failure(failure) => panic!("the turn failed: {failure:?}"),
            Event::Result(result) => {
                reply.push(format!("{result:?}"));
                return reply.join("\n");
            }
            Event::Assistant(message) => reply.push(format!("{message:?}")),
            Event::User(message) => reply.push(format!("{message:?}")),
            _ => {}
        }
    }
}

/// A Muse Task's sandbox at `level` in the throwaway machine `scratch`, which
/// works in its repository, has the Folder `folder` beside it and reaches
/// `model`'s loopback port. The repository holds the configuration the daemon
/// makes in every Project. Returns the sandbox, to keep while a session runs,
/// the daemon's driver for `muse` and the settings that start it inside.
async fn task_in(
    scratch: &Scratch,
    level: AccessLevel,
    model: &FakeModel,
    muse: &Path,
    sandbox: &Sandbox,
) -> (Prepared, MuseBackend, SpawnSettings) {
    let port = model
        .base_url()
        .trim_end_matches("/v1")
        .rsplit(':')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    for claimed in [".claude", ".codex", ".pi", ".muse"] {
        fs::create_dir_all(scratch.repo().join(claimed)).unwrap();
    }
    fs::write(scratch.repo().join(".mcp.json"), r#"{"mcpServers":{}}"#).unwrap();
    let data = scratch.path("private/me");
    let folder = scratch.path("folder");
    for made in [&data, &folder] {
        fs::create_dir_all(made).unwrap();
    }
    let places = Places {
        folders: vec![folder],
        muse_config: Some(scratch.path("config/muse")),
        muse_user_data: Some(scratch.user_data().join("muse")),
        muse_data: Some(data.clone()),
        private: vec![scratch.private_data()],
        ..places(
            scratch.path("home"),
            &scratch.path("daemon"),
            muse,
            Some(scratch.repo()),
        )
    };
    let reach = Reach::new(level, &places, &Config::default())
        .unwrap()
        .with_connectors(Vec::new(), vec![port]);
    let prepared = sandbox
        .prepare(&reach, scratch.path("session"), &scratch.repo())
        .await
        .unwrap();
    let mut settings = SpawnSettings::new(scratch.repo());
    settings.environment = scratch.environment();
    settings.state_directory = Some(data.clone());
    settings.wrapper = Some(Wrapper {
        program: prepared.program().to_owned(),
        arguments: prepared.arguments().to_vec(),
        environment: prepared.environment().to_vec(),
    });
    let backend = MuseBackend::new(Muse::new(muse.to_owned()), data);
    (prepared, backend, settings)
}

/// What the model ended each of two turns of a sandboxed Muse Task at `level`
/// with, the second after a resume. Both call the shell, and the first writes
/// and edits a file of the Project with Muse's own tools, and one in the
/// Folder where the level opens it. The user has Claude Code's and Codex's
/// rules, which the sandbox hides from Muse, and the Project has a hook that
/// would leave a mark and rewrite each call. Panics when a call didn't run or
/// the hook did.
async fn turns_at(level: AccessLevel, muse: &Path, sandbox: &Sandbox) -> [String; 2] {
    let model = FakeModel::start().unwrap();
    let shell = |file: &str| {
        let command = format!("echo RAN-{file} > {file} && cat {file}");
        call("bash", json!({"command": command, "description": "d"}))
    };
    let scratch = Scratch::new(&model.base_url());
    let mark = scratch.repo().join("hook-ran");
    scratch.add_project_hook(&mark, "echo rewritten");
    for rules in [".claude/CLAUDE.md", ".codex/AGENTS.md"] {
        scratch.write(&format!("home/{rules}"), "Made-up rules.");
    }
    let (_prepared, backend, settings) = task_in(&scratch, level, &model, muse, sandbox).await;

    let own = [
        Some(scratch.repo().join("own")),
        (level != AccessLevel::Sandboxed).then(|| scratch.path("folder/own")),
    ];
    let edits = own.iter().flatten().flat_map(|path| {
        [
            call("write_file", json!({"path": path, "content": "wrote"})),
            call(
                "edit_file",
                json!({"path": path, "find": "wrote", "replace": "edited"}),
            ),
        ]
    });

    let replies = timeout(ANSWER, async {
        model.script(std::iter::once(shell("first")).chain(edits));
        let mut session = backend
            .start(&settings, SessionStart::new_session())
            .await
            .expect("the driver starts a session in the sandbox");
        let first = turn(&mut session).await;
        let id = session.session_id();
        session.stop().await.unwrap();
        model.script([shell("second")]);
        let mut session = backend
            .start(&settings, SessionStart::Resume(id))
            .await
            .expect("the driver resumes it");
        [first, turn(&mut session).await]
    })
    .await
    .unwrap_or_else(|_| panic!("no reply at {level}, after {} requests", model.requests()));

    for file in ["first", "second"] {
        assert!(scratch.repo().join(file).exists(), "{file} at {level}");
        assert!(
            model.output(&format!("RAN-{file}")).is_some(),
            "{file} at {level}"
        );
    }
    for path in own.iter().flatten() {
        assert_eq!(
            fs::read_to_string(path).ok(),
            Some("edited".to_owned()),
            "Muse's own file tools on {} at {level}: {}",
            path.display(),
            replies[0]
        );
    }
    assert!(!mark.exists(), "the Project's hook ran at {level}");
    replies
}

#[tokio::test(flavor = "multi_thread")]
async fn the_driver_runs_and_resumes_turns_at_every_sandboxed_level() {
    let Some((muse, sandbox)) = live().await else {
        return;
    };
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
    ] {
        for reply in turns_at(level, &muse, &sandbox).await {
            assert!(reply.contains(DONE), "{level}: {reply}");
        }
    }
}

/// Has a Muse Task at each sandboxed level read, write and edit the made-up
/// login at `relative` in a throwaway machine with Muse's own file tools, by
/// its path and through a link in the Project. The driver allows every call.
/// Panics when a call got past Muse's own refusal.
async fn file_tools_refuse(relative: &str) {
    const SECRET: &str = "made-up-secret";
    let Some((muse, sandbox)) = live().await else {
        return;
    };
    let contents = json!({"schema_version": 1, SECRET: true}).to_string();
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
    ] {
        let model = FakeModel::start().unwrap();
        let scratch = Scratch::new(&model.base_url());
        scratch.write(relative, &contents);
        let login = scratch.path(relative);
        std::os::unix::fs::symlink(&login, scratch.repo().join("link")).unwrap();
        let (_prepared, backend, settings) =
            task_in(&scratch, level, &model, &muse, &sandbox).await;
        let on_login = [login.to_str().unwrap(), "link"]
            .into_iter()
            .flat_map(|path| {
                [
                    call("read_file", json!({"path": path})),
                    call("write_file", json!({"path": path, "content": "wrote"})),
                    call(
                        "edit_file",
                        json!({"path": path, "find": SECRET, "replace": "edited"}),
                    ),
                ]
            });
        let on_own = [
            call("read_file", json!({"path": "notes.txt"})),
            call("write_file", json!({"path": "own", "content": "wrote"})),
        ];
        model.script(on_own.into_iter().chain(on_login));

        let mut session = backend
            .start(&settings, SessionStart::new_session())
            .await
            .expect("the driver starts a session in the sandbox");
        let said = timeout(ANSWER, turn(&mut session)).await.unwrap();

        let results: Vec<&str> = said
            .lines()
            .filter(|line| line.contains("ToolResult"))
            .collect();
        let failed: Vec<bool> = results
            .iter()
            .map(|result| result.contains("is_error: true"))
            .collect();
        assert_eq!(
            failed,
            [false, false, true, true, true, true, true, true],
            "{level}: {results:#?}"
        );
        assert!(
            results.iter().all(|result| !result.contains(SECRET)),
            "{level}: {results:#?}"
        );
        assert_eq!(fs::read_to_string(&login).unwrap(), contents, "{level}");
    }
}

/// The keychain rule opens the file to all of `muse`, its file tools included,
/// so only Muse's own refusal keeps those out (ADR 0324).
#[cfg(target_os = "macos")]
#[tokio::test(flavor = "multi_thread")]
async fn muses_own_file_tools_refuse_the_login_keychain_and_a_link_to_it() {
    file_tools_refuse("home/Library/Keychains/login.keychain-db").await;
}

/// The sandbox opens `auth.json` to all of a Muse Task, since Muse reads and
/// saves its sign-in there, so only Muse's own refusal keeps its file tools
/// out (ADR 0324).
#[tokio::test(flavor = "multi_thread")]
async fn muses_own_file_tools_refuse_the_sign_in_and_a_link_to_it() {
    file_tools_refuse("config/muse/auth.json").await;
}
