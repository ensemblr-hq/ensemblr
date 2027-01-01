//! A smoke test against the `claude` the user has installed and logged in.
//!
//! It talks to the real API on the user's own account, so it's skipped
//! unless `CONCIERGE_LIVE_CLAUDE=1` and CI never runs it: `just
//! test-live-claude` does. `CONCIERGE_LIVE_CLAUDE_MODEL` picks the model,
//! Haiku by default because it's the cheapest.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside the #[test] function fail the test when claude misbehaves"
)]

use std::time::Duration;

use ensemblr_base::ThinkingLevel;
use ensemblr_claude::{Cli, CliBackend, CliSession, TESTED_VERSIONS, is_tested};
use ensemblr_harness::{
    Backend, ContentBlock, Delta, Event, LoginStatus, PermissionDecision, PermissionMode,
    PermissionRequest, Reply, ResultSubtype, Session, SessionStart, SettingSource, SpawnSettings,
    StreamEvent, TurnResult,
};
use tokio::time::timeout;

#[path = "live/background.rs"]
mod background;
#[path = "live/memory.rs"]
mod memory;
#[path = "live/shell.rs"]
mod shell;

/// How long one turn may take before the test gives up on it.
const TURN_TIMEOUT: Duration = Duration::from_secs(300);

fn enabled() -> bool {
    std::env::var("CONCIERGE_LIVE_CLAUDE").is_ok_and(|value| value == "1")
}

fn model() -> String {
    std::env::var("CONCIERGE_LIVE_CLAUDE_MODEL").unwrap_or_else(|_| "haiku".to_owned())
}

async fn next(session: &mut CliSession) -> Event {
    timeout(TURN_TIMEOUT, session.next_event())
        .await
        .expect("claude answers in time")
        .expect("claude is still running")
}

/// Reads events to the end of the turn, answering permission requests with
/// `decide`.
async fn finish_turn(
    session: &mut CliSession,
    mut decide: impl FnMut(&PermissionRequest) -> PermissionDecision,
) -> TurnResult {
    loop {
        match next(session).await {
            Event::PermissionRequest(request) => {
                let decision = decide(&request);
                session
                    .answer_permission(&request.id, decision)
                    .await
                    .unwrap();
            }
            Event::Result(result) => return result,
            _ => {}
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[expect(
    clippy::too_many_lines,
    reason = "one live session walked through every step in order, so it costs one login"
)]
async fn a_live_session_runs_an_approved_tool_survives_an_interrupt_and_resumes_by_id() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_CLAUDE=1 to run against the installed claude");
        return;
    }
    let cli = Cli::locate().await.expect("claude is installed");
    let version = cli.check_version().await.unwrap();
    assert!(
        is_tested(version),
        "Claude Code {version} is outside {TESTED_VERSIONS:?}"
    );
    assert_eq!(
        cli.login_status().await.unwrap(),
        LoginStatus::LoggedIn,
        "run `claude /login` first"
    );
    let backend = CliBackend::new(cli);
    let directory = tempfile::tempdir().unwrap();
    let settings = SpawnSettings {
        // Ask about every write, whatever the user's own default is.
        permission_mode: Some(PermissionMode::Default),
        model: Some(model()),
        ..SpawnSettings::new(directory.path())
    };
    let start = SessionStart::new_session();
    let mut session = backend.start(&settings, start).await.unwrap();
    assert_eq!(session.session_id(), start.session_id());

    // A prompt whose tool call needs permission, approved, and the title
    // Claude Code makes for the session from it.
    let first = "Use the Write tool to create a file named note.txt containing the single line: \
                 hello from concierge. Use no other tool. After writing it, reply with exactly: done";
    session.send_user_message(first).await.unwrap();
    let title = session.request_title(first).unwrap();
    let mut asked = Vec::new();
    let result = finish_turn(&mut session, |request| {
        asked.push(request.tool_name.clone());
        PermissionDecision::allow()
    })
    .await;
    assert!(!result.is_error, "{result:?}");
    assert_eq!(asked, ["Write"]);
    let title = timeout(TURN_TIMEOUT, title)
        .await
        .expect("a title in time")
        .unwrap();
    assert!(title.is_some_and(|title| !title.is_empty()));
    let note = std::fs::read_to_string(directory.path().join("note.txt")).unwrap();
    assert_eq!(note.trim(), "hello from concierge");

    // A long answer at another thinking level, interrupted once under way.
    session
        .set_thinking_level(ThinkingLevel::Low)
        .await
        .unwrap();
    session
        .send_user_message(
            "Write a numbered list of 300 short facts about the ocean, one per line, no preamble.",
        )
        .await
        .unwrap();
    let mut written = 0;
    while written < 10 {
        if let Event::Partial(partial) = next(&mut session).await
            && let StreamEvent::ContentBlockDelta {
                delta: Delta::Text { .. },
                ..
            } = partial.event
        {
            written += 1;
        }
    }
    session.interrupt().await.unwrap();
    let result = finish_turn(&mut session, |_| PermissionDecision::deny("not now")).await;
    assert!(result.is_error, "{result:?}");
    assert_eq!(result.subtype, ResultSubtype::ErrorDuringExecution);
    session.stop().await.unwrap();

    // The same session, resumed by id in a new process and another working
    // directory, as when a change of Access level moves a Task between its
    // Scratch and the home directory.
    let moved = tempfile::tempdir().unwrap();
    let moved_settings = SpawnSettings {
        working_directory: moved.path().to_owned(),
        ..settings.clone()
    };
    let mut resumed = backend
        .start(&moved_settings, SessionStart::Resume(start.session_id()))
        .await
        .unwrap();
    resumed
        .send_user_message(
            "What is the name of the file you created earlier in this conversation? \
             Reply with only the file name.",
        )
        .await
        .unwrap();
    let mut answer = String::new();
    let result = loop {
        match next(&mut resumed).await {
            Event::Assistant(assistant) => {
                for block in assistant.message.content {
                    if let ContentBlock::Text { text, .. } = block {
                        answer.push_str(&text);
                    }
                }
            }
            Event::Result(result) => break result,
            _ => {}
        }
    };
    assert!(!result.is_error, "{result:?}");
    assert_eq!(result.session_id, start.session_id().to_string());
    assert!(answer.contains("note.txt"), "{answer:?}");
    resumed.stop().await.unwrap();
}

/// The calls one turn's hook and permission requests named.
#[derive(Default)]
struct Calls {
    hooked: Vec<PermissionRequest>,
    asked: Vec<PermissionRequest>,
}

impl Calls {
    /// The hook's Bash call of `command`.
    fn hooked_command(&self, command: &str) -> &PermissionRequest {
        self.hooked
            .iter()
            .find(|call| call.input["command"] == command)
            .unwrap_or_else(|| panic!("no hook for {command}: {:?}", self.hooked))
    }

    /// Whether a permission request came for the call the hook saw as `call`.
    fn asked_about(&self, call: &PermissionRequest) -> bool {
        self.asked
            .iter()
            .any(|asked| asked.tool_use_id == call.tool_use_id)
    }
}

/// Allow rules for the commands the hook test runs without being asked. They
/// go in by `--settings`: Claude Code ignores the allow rules of a project
/// nobody has trusted.
const ALLOWS_MKDIR: &str =
    r#"{"permissions": {"allow": ["Bash(mkdir:*)", "Bash(touch skill-ran)", "Skill"]}}"#;

/// A project with a skill that runs a command while it loads.
fn project_with_a_skill() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    let skill = directory.path().join(".claude/skills/probe");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: probe\ndescription: Prints a probe line.\nallowed-tools: Bash(touch \
         skill-ran)\n---\n\n!`touch skill-ran`\n\nThat is the probe line.\n",
    )
    .unwrap();
    directory
}

/// Sends `prompt` and reads the turn, refusing at the hook the command that
/// makes `refused-dir` and allowing everything else.
async fn hooked_turn(session: &mut CliSession, prompt: &str) -> (Calls, TurnResult) {
    session.send_user_message(prompt).await.unwrap();
    let mut calls = Calls::default();
    loop {
        let (request, decision) = match next(session).await {
            Event::ToolGate(request) => {
                let refused = request.input["command"] == "mkdir refused-dir";
                calls.hooked.push(request.clone());
                let decision = if refused {
                    PermissionDecision::deny("The user said no.")
                } else {
                    PermissionDecision::allow()
                };
                (request, decision)
            }
            Event::PermissionRequest(request) => {
                calls.asked.push(request.clone());
                (request, PermissionDecision::allow())
            }
            Event::Result(result) => return (calls, result),
            _ => continue,
        };
        session
            .answer_permission(&request.id, decision)
            .await
            .unwrap();
    }
}

/// The hook comes before the allow rules, can refuse what they allow, and
/// names a call exactly as the permission request after it does. A command a
/// skill runs while loading reaches neither.
///
/// The temporary project's path is made canonical: Claude Code asks about a
/// path that leaves the working directory, as a symlinked one would.
#[tokio::test(flavor = "multi_thread")]
async fn a_live_hook_sees_a_call_before_the_allow_rules_and_names_it_like_the_request() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_CLAUDE=1 to run against the installed claude");
        return;
    }
    let backend = CliBackend::new(Cli::locate().await.expect("claude is installed"));
    let directory = project_with_a_skill();
    let project = directory.path().canonicalize().unwrap();
    let settings = SpawnSettings {
        permission_mode: Some(PermissionMode::Default),
        model: Some(model()),
        setting_sources: Some(vec![SettingSource::Project]),
        settings: Some(ALLOWS_MKDIR.to_owned()),
        gate_tool_calls: true,
        ..SpawnSettings::new(&project)
    };
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    let prompt = "Do these in order, exactly one tool call for each, with the commands as written, \
                  and go on if one is refused. 1. Bash: mkdir allowed-dir  2. Bash: mkdir \
                  refused-dir  3. Bash: touch marker.txt  4. Write tool: create note.txt \
                  containing hi  5. Skill tool: load the skill named probe. Then reply: done";
    let (calls, result) = hooked_turn(&mut session, prompt).await;
    session.stop().await.unwrap();

    assert!(!result.is_error, "{result:?}");
    let allowed = calls.hooked_command("mkdir allowed-dir");
    assert!(!calls.asked_about(allowed), "{:?}", calls.asked);
    assert!(project.join("allowed-dir").is_dir());
    calls.hooked_command("mkdir refused-dir");
    assert!(!project.join("refused-dir").exists());
    assert!(calls.asked_about(calls.hooked_command("touch marker.txt")));
    for asked in &calls.asked {
        let hooked = calls
            .hooked
            .iter()
            .find(|call| call.tool_use_id == asked.tool_use_id)
            .unwrap_or_else(|| panic!("asked without a hook: {asked:?}"));
        assert_eq!(
            (&hooked.tool_name, &hooked.input, &hooked.agent_id),
            (&asked.tool_name, &asked.input, &asked.agent_id)
        );
    }
    assert!(calls.asked.iter().any(|call| call.tool_name == "Write"));
    assert!(calls.hooked.iter().any(|call| call.tool_name == "Skill"));
    assert!(project.join("skill-ran").is_file(), "{:?}", calls.hooked);
    assert!(
        calls
            .hooked
            .iter()
            .chain(&calls.asked)
            .all(|call| call.input["command"] != "touch skill-ran"),
        "{:?}",
        calls.hooked
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_live_question_gets_the_users_own_answer_back() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_CLAUDE=1 to run against the installed claude");
        return;
    }
    let cli = Cli::locate().await.expect("claude is installed");
    let backend = CliBackend::new(cli);
    let directory = tempfile::tempdir().unwrap();
    let settings = SpawnSettings {
        permission_mode: Some(PermissionMode::Default),
        model: Some(model()),
        ..SpawnSettings::new(directory.path())
    };
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    // The answer is typed under "Other", so Claude can only know it from
    // the answers the session sends back.
    session
        .send_user_message(
            "Use the AskUserQuestion tool to ask me one question: which colour I prefer, with the \
             options Red and Blue. Use no other tool. Once I answer, reply with only the colour I \
             gave, in lowercase.",
        )
        .await
        .unwrap();
    let mut asked = 0;
    let result = loop {
        match next(&mut session).await {
            Event::Question(request) => {
                asked += 1;
                let replies: Vec<Reply> = request
                    .questions
                    .iter()
                    .map(|_| Reply {
                        other: Some("green".to_owned()),
                        ..Reply::default()
                    })
                    .collect();
                let answers = request.answer(&replies).unwrap();
                session
                    .answer_permission(&request.id, answers.decision)
                    .await
                    .unwrap();
            }
            Event::PermissionRequest(request) => {
                session
                    .answer_permission(&request.id, PermissionDecision::deny("not now"))
                    .await
                    .unwrap();
            }
            Event::Result(result) => break result,
            _ => {}
        }
    };
    session.stop().await.unwrap();

    assert_eq!(asked, 1, "Claude asks once");
    assert!(!result.is_error, "{result:?}");
    let reply = result.result.unwrap_or_default().to_lowercase();
    assert!(reply.contains("green"), "Claude replied {reply:?}");
}
