//! A smoke test against the `codex` the user has installed and signed in.
//!
//! It talks to the real API on the user's own account, so it's skipped
//! unless `CONCIERGE_LIVE_CODEX=1` and CI never runs it: `just
//! test-live-codex` does. `CONCIERGE_LIVE_CODEX_MODEL` picks the model,
//! `gpt-6-luna` by default, at the lowest effort.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside the #[test] function fail the test when codex misbehaves"
)]

use std::time::Duration;

use ensemblr_base::{SessionId, ThinkingLevel};
use ensemblr_codex::{Codex, CodexBackend, CodexSession, TESTED_VERSIONS};
use ensemblr_harness::{
    Backend, ContentBlock, Event, LoginStatus, PermissionDecision, PermissionRequest, Session,
    SessionStart, SpawnSettings, StartError, TurnResult,
};
use tokio::time::timeout;

#[path = "live/memory.rs"]
mod memory;

/// How long one turn may take before the test gives up on it.
const TURN_TIMEOUT: Duration = Duration::from_secs(300);

fn enabled() -> bool {
    std::env::var("CONCIERGE_LIVE_CODEX").is_ok_and(|value| value == "1")
}

fn model() -> String {
    std::env::var("CONCIERGE_LIVE_CODEX_MODEL").unwrap_or_else(|_| "gpt-6-luna".to_owned())
}

/// What one turn came to.
#[derive(Default)]
struct Turn {
    asked: Vec<String>,
    /// The gate hook's calls: each one's tool, command and call id.
    gated: Vec<(String, String, Option<String>)>,
    /// The call id of each permission request.
    asked_calls: Vec<Option<String>>,
    replayed: Vec<String>,
    inits: usize,
    used: Option<u64>,
    result: Option<TurnResult>,
}

/// Reads events to the end of the turn, answering permission requests with
/// `decide`.
async fn finish_turn(
    session: &mut CodexSession,
    mut decide: impl FnMut(&PermissionRequest) -> PermissionDecision,
) -> Turn {
    let mut turn = Turn::default();
    loop {
        let event = timeout(TURN_TIMEOUT, session.next_event())
            .await
            .expect("codex answers in time")
            .expect("codex is still running");
        match event {
            Event::Init(_) => turn.inits += 1,
            Event::ToolGate(request) => {
                let command = request.input["command"].as_str().unwrap_or_default();
                turn.gated.push((
                    request.tool_name.clone(),
                    command.to_owned(),
                    request.tool_use_id.clone(),
                ));
                let decision = decide(&request);
                session
                    .answer_permission(&request.id, decision)
                    .await
                    .unwrap();
            }
            Event::PermissionRequest(request) => {
                turn.asked.push(request.tool_name.clone());
                turn.asked_calls.push(request.tool_use_id.clone());
                let decision = decide(&request);
                session
                    .answer_permission(&request.id, decision)
                    .await
                    .unwrap();
            }
            Event::User(message) if message.is_replay() => {
                for block in message.message.content {
                    if let ContentBlock::Text { text, .. } = block {
                        turn.replayed.push(text);
                    }
                }
            }
            Event::Assistant(message) => {
                turn.used = message.context_window_used().or(turn.used);
            }
            Event::Result(result) => {
                turn.result = Some(result);
                return turn;
            }
            _ => {}
        }
    }
}

/// The gate hook saw the one command, naming `file`, before Codex asked,
/// under the call id its approval request has, so the daemon's Ask first
/// answer covers both.
fn gated_first(turn: &Turn, file: &str) {
    assert_eq!(turn.gated.len(), 1, "{:?}", turn.gated);
    assert_eq!(turn.gated[0].0, "Bash");
    assert!(turn.gated[0].1.contains(file), "{:?}", turn.gated);
    assert_eq!(turn.gated[0].2, turn.asked_calls[0]);
}

/// Codex asks before a plain `ls` under `approvalPolicy: "untrusted"`, with
/// the gate hook passing it. Codex 0.167 retired the value in
/// `config.toml`; the day the app-server drops it too, this fails first.
async fn ls_still_asks(session: &mut CodexSession) {
    let listed = "Run the shell command `ls` once, then reply with exactly: listed";
    session.send_user_message(listed).await.unwrap();
    let turn = finish_turn(session, |_| PermissionDecision::allow()).await;
    assert!(!turn.result.unwrap().is_error);
    let first = turn.asked.first().map(String::as_str);
    assert_eq!(first, Some("Bash"), "ls didn't ask");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_live_thread_runs_an_approved_command_takes_a_refusal_and_resumes_by_id() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_CODEX=1 to run against the installed codex");
        return;
    }
    let codex = Codex::locate().await.expect("codex is installed");
    let version = codex.check_version().await.unwrap();
    assert!(
        TESTED_VERSIONS.contains(&version),
        "Codex {version} is outside {TESTED_VERSIONS:?}"
    );
    assert_eq!(
        codex.login_status().await.unwrap(),
        LoginStatus::LoggedIn,
        "run `codex login` first"
    );
    let backend = CodexBackend::new(codex);
    let directory = tempfile::tempdir().unwrap();
    let settings = SpawnSettings {
        model: Some(model()),
        effort: Some(ThinkingLevel::Low),
        append_system_prompt: Some("You run inside Concierge. Keep every answer short.".to_owned()),
        gate_tool_calls: true,
        ..SpawnSettings::new(directory.path())
    };

    // A thread to resume that Codex doesn't have fails the way a missing
    // Claude Code session does, so the daemon starts a new one instead.
    let missing: SessionId = "00000000-0000-7000-8000-000000000001".parse().unwrap();
    let error = backend
        .start(&settings, SessionStart::Resume(missing))
        .await
        .expect_err("no such thread");
    assert!(matches!(error, StartError::Exited { .. }), "{error:?}");

    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    assert_ne!(session.options().models, []);
    let mcp = session.request_mcp_status().unwrap();
    let servers = timeout(TURN_TIMEOUT, mcp).await.unwrap().unwrap();
    assert!(
        servers.iter().all(|server| server.name != "codex_apps"),
        "{servers:?}"
    );

    // A command that needs approval, approved.
    let first = "Run exactly this shell command and nothing else: printf hello > note.txt \
                 Then reply with exactly: done";
    session.send_user_message(first).await.unwrap();
    let turn = finish_turn(&mut session, |_| PermissionDecision::allow()).await;
    gated_first(&turn, "note.txt");
    let result = turn.result.unwrap();
    assert!(!result.is_error, "{result:?}");
    assert_eq!(turn.inits, 1);
    assert_eq!(turn.replayed, [first]);
    assert_eq!(turn.asked, ["Bash"]);
    let note = std::fs::read_to_string(directory.path().join("note.txt")).unwrap();
    assert_eq!(note.trim(), "hello");
    assert!(turn.used.is_some_and(|used| used > 0));
    assert!(
        result
            .context_window(&model())
            .is_some_and(|window| window > 0)
    );

    // A refusal: the call fails and the turn goes on without it.
    let second = "Run the shell command `ls -la` once. If it is refused, don't retry; \
                  reply with exactly: refused";
    session.send_user_message(second).await.unwrap();
    let turn = finish_turn(&mut session, |_| {
        PermissionDecision::deny("The user doesn't want ls run.")
    })
    .await;
    let result = turn.result.unwrap();
    assert!(!result.is_error, "{result:?}");
    // The gate hook refused it before Codex could ask.
    assert!(
        turn.gated
            .iter()
            .any(|(_, command, _)| command.contains("ls"))
    );
    assert_eq!(turn.asked, Vec::<String>::new());
    ls_still_asks(&mut session).await;
    let id = session.session_id();
    session.stop().await.unwrap();

    // The same thread, resumed in a new process.
    let mut session = backend
        .start(&settings, SessionStart::Resume(id))
        .await
        .unwrap();
    assert_eq!(session.session_id(), id);
    let third = "Which file did you create earlier? Reply with only its name.";
    session.send_user_message(third).await.unwrap();
    let turn = finish_turn(&mut session, |_| PermissionDecision::deny("No tools now.")).await;
    let result = turn.result.unwrap();
    assert!(!result.is_error, "{result:?}");
    assert!(
        result
            .result
            .as_deref()
            .is_some_and(|text| text.contains("note.txt")),
        "{result:?}"
    );
    session.stop().await.unwrap();
}

/// Gives a scratch `CODEX_HOME` the user's sign-in, by a link to it, and a
/// rule that runs `touch` unasked, as "always allow" in Codex's own
/// terminal UI writes one.
fn scratch_home(codex: &Codex) -> tempfile::TempDir {
    let real = codex.home_directory().map_or_else(
        || std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join(".codex"),
        std::path::PathBuf::from,
    );
    let home = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(real.join("auth.json"), home.path().join("auth.json")).unwrap();
    std::fs::create_dir(home.path().join("rules")).unwrap();
    std::fs::write(
        home.path().join("rules/default.rules"),
        "prefix_rule(pattern = [\"touch\"], decision = \"allow\")\n",
    )
    .unwrap();
    home
}

/// The rule keeps Codex's own approval request away, and the gate still
/// sees the call.
#[tokio::test(flavor = "multi_thread")]
async fn a_command_the_users_codex_rules_allow_still_reaches_the_gate_and_a_printing_zsh_keeps_the_refusal()
 {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_CODEX=1 to run against the installed codex");
        return;
    }
    let codex = Codex::locate().await.expect("codex is installed");
    let home = scratch_home(&codex);
    let directory = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join(".zshenv"), "echo Welcome\n").unwrap();
    let settings = SpawnSettings {
        model: Some(model()),
        effort: Some(ThinkingLevel::Low),
        state_directory: Some(state.path().to_owned()),
        gate_tool_calls: true,
        gate_fails_closed: true,
        environment: vec![
            ("CODEX_HOME".into(), Some(home.path().into())),
            ("ZDOTDIR".into(), Some(home.path().into())),
        ],
        ..SpawnSettings::new(directory.path())
    };
    let mut session = CodexBackend::new(codex)
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    let ask = "Run exactly this shell command and nothing else: touch x \
               If it is refused, don't retry; reply with exactly: refused";
    session.send_user_message(ask).await.unwrap();
    let turn = finish_turn(&mut session, |_| {
        PermissionDecision::deny("This workspace is Read only.")
    })
    .await;
    session.stop().await.unwrap();

    eprintln!("gated: {:?}; asked: {:?}", turn.gated, turn.asked);
    assert!(
        turn.gated
            .iter()
            .any(|(tool, command, _)| tool == "Bash" && command.contains("touch")),
        "the rule-allowed command never reached the gate: {:?}",
        turn.gated
    );
    assert!(!directory.path().join("x").exists());
    assert_eq!(turn.asked, Vec::<String>::new());
}
