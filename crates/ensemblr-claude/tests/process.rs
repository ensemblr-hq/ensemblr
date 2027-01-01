//! The CLI backend against a fake `claude` (`tests/support/fake-claude`)
//! that plays a scenario: real processes and pipes, scripted answers.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_base::ThinkingLevel;
use ensemblr_claude::{
    Cli, CliBackend, CliSession, is_tested, resume_refused, session_not_found, skill_command,
};
use ensemblr_harness::{
    Backend, BackgroundStop, BranchPoint, CliVersion, Event, GroupLedger, LoginStatus,
    McpServerConfig, McpServerState, PermissionDecision, Registration, Reply, Session,
    SessionError, SessionStart, SpawnSettings, StartError, Wrapper,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::time::{Instant, timeout};

const FAKE_CLAUDE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/fake-claude");

/// Every session starts with the `initialize` handshake.
const HANDSHAKE: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
"#;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// A fake `claude` with its own scenario, and the files it reports into.
struct Fake {
    directory: TempDir,
}

impl Fake {
    fn new(scenario: &str) -> Self {
        Self::with_environment(scenario, &[])
    }

    fn with_environment(scenario: &str, environment: &[(&str, &str)]) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name).display().to_string();
        fs::write(path("scenario"), scenario).unwrap();
        fs::create_dir(path("work")).unwrap();

        let files = [
            ("FAKE_CLAUDE_SCENARIO", path("scenario")),
            ("FAKE_CLAUDE_ARGS", path("arguments")),
            ("FAKE_CLAUDE_STDIN", path("stdin")),
        ];
        let extra = environment
            .iter()
            .map(|&(name, value)| (name, value.to_owned()));
        let mut wrapper = String::from("#!/bin/sh\n");
        for (name, value) in files.into_iter().chain(extra) {
            // A default: a value the session's own environment sets wins. The
            // value stays single-quoted, so JSON's braces and quotes stay literal.
            writeln!(
                wrapper,
                "[ -n \"${{{name}+set}}\" ] || {name}='{value}'; export {name}"
            )
            .unwrap();
        }
        writeln!(wrapper, "exec /bin/sh '{FAKE_CLAUDE}' \"$@\"").unwrap();
        fs::write(path("claude"), wrapper).unwrap();
        fs::set_permissions(path("claude"), fs::Permissions::from_mode(0o755)).unwrap();
        Self { directory }
    }

    fn cli(&self) -> Cli {
        Cli::at(self.directory.path().join("claude"))
    }

    fn backend(&self) -> CliBackend {
        CliBackend::new(self.cli())
    }

    fn settings(&self) -> SpawnSettings {
        SpawnSettings::new(self.directory.path().join("work"))
    }

    async fn start(&self) -> CliSession {
        self.backend()
            .start(&self.settings(), SessionStart::new_session())
            .await
            .unwrap()
    }

    /// The arguments the session's process got.
    fn arguments(&self) -> Vec<String> {
        let arguments = fs::read_to_string(self.directory.path().join("arguments")).unwrap();
        arguments.lines().map(str::to_owned).collect()
    }

    /// Every line the session wrote to the process, as JSON, but for the
    /// `get_settings` request every session left at Claude Code's own
    /// effort sends as it starts, which only the tests about it look for.
    fn stdin(&self) -> Vec<Value> {
        self.everything_written()
            .into_iter()
            .filter(|line| line["request"]["subtype"] != "get_settings")
            .collect()
    }

    /// Every line the session wrote to the process, as JSON.
    fn everything_written(&self) -> Vec<Value> {
        let stdin = fs::read_to_string(self.directory.path().join("stdin")).unwrap_or_default();
        stdin
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

async fn next(session: &mut CliSession) -> Option<Event> {
    timeout(PATIENCE, session.next_event())
        .await
        .expect("an event in time")
}

fn result_line() -> &'static str {
    r#"> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}"#
}

#[tokio::test]
async fn a_session_starts_with_the_handshake_and_the_full_command_line() {
    let fake = Fake::new(HANDSHAKE);
    let start = SessionStart::new_session();

    let mut session = fake.backend().start(&fake.settings(), start).await.unwrap();
    assert_eq!(session.session_id(), start.session_id());
    let exit = session.stop().await.unwrap();

    assert_eq!(exit.code, Some(0));
    assert_eq!(
        fake.everything_written(),
        [
            json!({"type": "control_request", "request_id": "concierge-1", "request": {"subtype": "initialize"}}),
            json!({"type": "control_request", "request_id": "concierge-2", "request": {"subtype": "get_settings"}}),
        ]
    );
    let arguments = fake.arguments();
    assert!(arguments.contains(&format!("--session-id={}", start.session_id())));
    for flag in [
        "-p",
        "--include-partial-messages",
        "--permission-prompts",
        "--permission-prompt-tool",
    ] {
        assert!(
            arguments.iter().any(|a| a == flag),
            "{flag} missing from {arguments:?}"
        );
    }
}

/// A ledger that remembers the groups it was told of and how many of their
/// registrations are still held.
#[derive(Debug, Default)]
struct Notebook {
    groups: Mutex<Vec<u32>>,
    held: Arc<AtomicUsize>,
}

struct Held(Arc<AtomicUsize>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl GroupLedger for Notebook {
    fn started(&self, group: u32) -> Registration {
        self.groups.lock().unwrap().push(group);
        self.held.fetch_add(1, Ordering::SeqCst);
        Registration::new(Held(Arc::clone(&self.held)))
    }
}

#[tokio::test]
async fn a_started_claude_is_on_the_ledger_until_it_is_reaped() {
    let fake = Fake::new(HANDSHAKE);
    let ledger = Arc::new(Notebook::default());

    let mut session = fake
        .backend()
        .with_ledger(ledger.clone())
        .start(&fake.settings(), SessionStart::new_session())
        .await
        .unwrap();

    assert_eq!(ledger.groups.lock().unwrap().len(), 1);
    assert!(ledger.groups.lock().unwrap()[0] > 1);
    assert_eq!(ledger.held.load(Ordering::SeqCst), 1);
    session.stop().await.unwrap();
    assert_eq!(ledger.held.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_dropped_session_leaves_the_ledger() {
    let fake = Fake::new(HANDSHAKE);
    let ledger = Arc::new(Notebook::default());

    let session = fake
        .backend()
        .with_ledger(ledger.clone())
        .start(&fake.settings(), SessionStart::new_session())
        .await
        .unwrap();
    drop(session);

    assert_eq!(ledger.held.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_wrapper_starts_claude_with_its_own_arguments_and_variables() {
    let fake = Fake::new(HANDSHAKE);
    let directory = fake.directory.path();
    let marker = directory.join("wrapped");
    let script = directory.join("wrapper");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n[ \"$1\" = --first ] || exit 9\nshift\n\
             echo \"$WRAPPED_BY $1\" > '{}'\nexec \"$@\"\n",
            marker.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let settings = SpawnSettings {
        wrapper: Some(Wrapper {
            program: script,
            arguments: vec!["--first".into()],
            environment: vec![("WRAPPED_BY".into(), "sandbox".into())],
        }),
        ..fake.settings()
    };
    let start = SessionStart::new_session();

    let mut session = fake.backend().start(&settings, start).await.unwrap();
    session.stop().await.unwrap();

    let wrapped = fs::read_to_string(&marker).unwrap();
    let claude = directory.join("claude");
    assert_eq!(wrapped.trim(), format!("sandbox {}", claude.display()));
    assert!(
        fake.arguments()
            .contains(&format!("--session-id={}", start.session_id()))
    );
}

#[tokio::test]
async fn a_session_resumes_by_id() {
    let fake = Fake::new(HANDSHAKE);
    let start = SessionStart::Resume(SessionStart::new_session().session_id());

    let mut session = fake.backend().start(&fake.settings(), start).await.unwrap();
    session.stop().await.unwrap();

    let arguments = fake.arguments();
    assert!(arguments.contains(&format!("--resume={}", start.session_id())));
    assert!(!arguments.iter().any(|a| a.starts_with("--session-id")));
}

#[tokio::test]
async fn a_user_who_is_not_logged_in_gets_not_logged_in() {
    let fake = Fake::with_environment(HANDSHAKE, &[("FAKE_CLAUDE_LOGGED_IN", "0")]);

    let started = fake
        .backend()
        .start(&fake.settings(), SessionStart::new_session())
        .await;

    assert!(
        matches!(started, Err(StartError::NotLoggedIn)),
        "{started:?}"
    );
}

#[tokio::test]
async fn a_login_only_the_sessions_environment_has_lets_it_start() {
    let fake = Fake::with_environment(HANDSHAKE, &[("FAKE_CLAUDE_LOGGED_IN", "0")]);
    let mut settings = fake.settings();
    settings
        .environment
        .push(("FAKE_CLAUDE_LOGGED_IN".into(), Some("1".into())));

    let started = fake
        .backend()
        .start(&settings, SessionStart::new_session())
        .await;

    assert!(started.is_ok(), "{started:?}");
}

#[tokio::test]
async fn a_login_found_relative_to_the_sessions_directory_lets_it_start() {
    let fake = Fake::with_environment(HANDSHAKE, &[("FAKE_CLAUDE_LOGGED_IN", "0")]);
    let mut settings = fake.settings();
    fs::write(settings.working_directory.join("signed-in"), "").unwrap();
    settings
        .environment
        .push(("FAKE_CLAUDE_LOGIN_FILE".into(), Some("signed-in".into())));

    let started = fake
        .backend()
        .start(&settings, SessionStart::new_session())
        .await;

    assert!(started.is_ok(), "{started:?}");
}

#[tokio::test]
async fn a_message_comes_back_as_typed_events_in_order() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}","model":"m"}}
> {{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"do"}}}}}}
> {{"type":"assistant","message":{{"content":[{{"type":"text","text":"done"}}]}}}}
{}
"#,
        result_line()
    ));
    let mut session = fake.start().await;

    session.send_user_message("hello").await.unwrap();
    let mut kinds = Vec::new();
    while let Some(event) = next(&mut session).await {
        let done = matches!(event, Event::Result(_));
        kinds.push(match event {
            Event::Init(init) => {
                assert_eq!(init.session_id, session.session_id().to_string());
                "init"
            }
            Event::Partial(_) => "partial",
            Event::Assistant(_) => "assistant",
            Event::Result(_) => "result",
            other => panic!("unexpected {other:?}"),
        });
        if done {
            break;
        }
    }

    assert_eq!(kinds, ["init", "partial", "assistant", "result"]);
    assert_eq!(fake.stdin()[1]["message"]["content"][0]["text"], "hello");
}

#[tokio::test]
/// Reports a typed failure with the provider's detail before the final result.
async fn a_context_failure_arrives_before_its_result() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
> {{"type":"assistant","error":"invalid_request","message":{{"model":"<synthetic>","content":[{{"type":"text","text":"Prompt too long"}}]}}}}
> {{"type":"result","subtype":"error_during_execution","terminal_reason":"prompt_too_long","api_error_status":400,"errors":["Prompt too long"],"result":"Try a shorter prompt"}}
"#
    ));
    let mut session = fake.start().await;
    session.send_user_message("hello").await.unwrap();

    assert!(matches!(
        next(&mut session).await,
        Some(Event::Assistant(_))
    ));
    assert_eq!(
        next(&mut session).await,
        Some(Event::Failure(ensemblr_harness::HarnessFailure {
            kind: ensemblr_harness::FailureKind::ContextFull,
            text: Some("Prompt too long\nTry a shorter prompt".into()),
            http_status: Some(400),
        })),
    );
    assert!(matches!(next(&mut session).await, Some(Event::Result(_))));
}

#[tokio::test]
async fn a_permission_request_is_answered_with_the_input_claude_asked_for() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
> {{"type":"control_request","request_id":"perm-1","request":{{"subtype":"can_use_tool","tool_name":"Write","input":{{"file_path":"/tmp/x","content":"hi"}},"tool_use_id":"toolu_1"}}}}
<
{}
"#,
        result_line()
    ));
    let mut session = fake.start().await;
    session.send_user_message("write it").await.unwrap();

    let Some(Event::PermissionRequest(request)) = next(&mut session).await else {
        panic!("no permission request");
    };
    assert_eq!(request.tool_name, "Write");
    session
        .answer_permission(&request.id, PermissionDecision::allow())
        .await
        .unwrap();
    assert!(matches!(next(&mut session).await, Some(Event::Result(_))));
    session.stop().await.unwrap();

    assert_eq!(
        fake.stdin()[2],
        json!({
            "type": "control_response",
            "response": {
                "subtype": "success",
                "request_id": "perm-1",
                "response": {
                    "behavior": "allow",
                    "updatedInput": {"file_path": "/tmp/x", "content": "hi"},
                    "toolUseID": "toolu_1",
                },
            },
        })
    );
}

#[tokio::test]
async fn questions_are_answered_by_allowing_the_call_with_the_answers_in_its_input() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
> {{"type":"control_request","request_id":"perm-6","request":{{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{{"questions":[{{"question":"Which format?","header":"Format","multiSelect":false,"options":[{{"label":"Summary","description":"Brief"}},{{"label":"Detailed","description":"Long"}}]}}]}},"tool_use_id":"toolu_6"}}}}
<
{}
"#,
        result_line()
    ));
    let mut session = fake.start().await;
    session.send_user_message("ask me").await.unwrap();

    let Some(Event::Question(request)) = next(&mut session).await else {
        panic!("no question");
    };
    let answers = request
        .answer(&[Reply {
            picked: vec!["Detailed".to_owned()],
            other: None,
            notes: Some("with examples".to_owned()),
        }])
        .unwrap();
    session
        .answer_permission(&request.id, answers.decision)
        .await
        .unwrap();
    assert!(matches!(next(&mut session).await, Some(Event::Result(_))));
    session.stop().await.unwrap();

    assert_eq!(
        fake.stdin()[2]["response"]["response"],
        json!({
            "behavior": "allow",
            "updatedInput": {
                "questions": [{
                    "question": "Which format?",
                    "header": "Format",
                    "multiSelect": false,
                    "options": [
                        {"label": "Summary", "description": "Brief"},
                        {"label": "Detailed", "description": "Long"},
                    ],
                }],
                "answers": {"Which format?": "Detailed"},
                "annotations": {"Which format?": {"notes": "with examples"}},
            },
            "toolUseID": "toolu_6",
        })
    );
}

#[tokio::test]
async fn a_withdrawn_permission_request_can_no_longer_be_answered() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
> {{"type":"control_request","request_id":"perm-2","request":{{"subtype":"can_use_tool","tool_name":"Write","input":{{}}}}}}
> {{"type":"control_cancel_request","request_id":"perm-2"}}
"#
    ));
    let mut session = fake.start().await;
    session.send_user_message("write it").await.unwrap();

    let Some(Event::PermissionRequest(request)) = next(&mut session).await else {
        panic!("no permission request");
    };
    let Some(Event::PermissionCancelled(cancelled)) = next(&mut session).await else {
        panic!("not withdrawn");
    };
    assert_eq!(cancelled, request.id);
    let answered = session
        .answer_permission(&request.id, PermissionDecision::deny("no"))
        .await;

    assert!(
        matches!(answered, Err(SessionError::UnknownPermissionRequest(ref id)) if *id == request.id),
        "{answered:?}"
    );
}

#[tokio::test]
async fn interrupts_and_model_switches_wait_for_the_clis_answer() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{"still_queued":[]}}}}}}
<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
<
> {{"type":"control_response","response":{{"subtype":"error","request_id":"{{{{request_id}}}}","error":"no such model"}}}}
"#
    ));
    let mut session = fake.start().await;

    session.interrupt().await.unwrap();
    session.set_model(Some("opus")).await.unwrap();
    let refused = session.set_model(Some("nothing")).await;
    session.stop().await.unwrap();

    assert!(
        matches!(refused, Err(SessionError::Refused(ref message)) if message == "no such model"),
        "{refused:?}"
    );
    let requests: Vec<_> = fake.stdin()[1..]
        .iter()
        .map(|line| line["request"].clone())
        .collect();
    assert_eq!(
        requests,
        [
            json!({"subtype": "interrupt"}),
            json!({"subtype": "set_model", "model": "opus"}),
            json!({"subtype": "set_model", "model": "nothing"}),
        ]
    );
}

#[tokio::test]
async fn the_handshake_says_which_models_and_commands_the_session_offers() {
    let fake = Fake::new(
        r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{"commands":[{"name":"review","description":"Review a change","argumentHint":"<pr>"}],"models":[{"value":"default","displayName":"Default"},{"value":"opus","displayName":"Opus","description":"For complex work"}]}}}
<
> {"type":"system","subtype":"init","session_id":"s","slash_commands":["compact","review"]}
"#,
    );
    let mut session = fake.start().await;
    let offered = session.options().clone();
    session.send_user_message("hi").await.unwrap();
    assert!(matches!(next(&mut session).await, Some(Event::Init(_))));
    let after_init = session.options().clone();
    session.stop().await.unwrap();

    let models: Vec<&str> = offered.models.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(models, ["default", "opus"]);
    assert_eq!(offered.models[1].description, "For complex work");
    assert_eq!(offered.commands.len(), 1);
    assert_eq!(offered.commands[0].argument_hint, "<pr>");
    let commands: Vec<&str> = after_init
        .commands
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(commands, ["review", "compact"]);
}

/// Claude Code 2.1.304's answer to `get_settings`, cut down to what the
/// session reads, in a session on Opus 5.5 left at Claude Code's effort.
const SETTINGS: &str =
    r#"{"effective":{},"sources":[],"applied":{"model":"claude-opus-5-5","effort":"xhigh"}}"#;

/// A handshake that lists Claude Code's own pick and two models.
const HANDSHAKE_WITH_MODELS: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{"models":[{"value":"default","resolvedModel":"claude-opus-5-5","supportedEffortLevels":["low","high","xhigh"]},{"value":"opus","resolvedModel":"claude-opus-5-5","supportedEffortLevels":["low","high","xhigh"]},{"value":"fable","resolvedModel":"claude-fable-5-1","supportedEffortLevels":["low","high"]}]}}}
"#;

fn default_levels(session: &CliSession) -> Vec<(String, Option<ThinkingLevel>)> {
    session
        .options()
        .models
        .iter()
        .map(|model| (model.value.clone(), model.default_level()))
        .collect()
}

#[tokio::test]
async fn a_session_left_at_claude_codes_effort_learns_which_effort_that_is() {
    let fake = Fake::with_environment(HANDSHAKE_WITH_MODELS, &[("FAKE_CLAUDE_SETTINGS", SETTINGS)]);
    let mut session = fake.start().await;
    let levels = default_levels(&session);
    session.stop().await.unwrap();

    assert_eq!(
        levels,
        [
            ("default".to_owned(), Some(ThinkingLevel::Xhigh)),
            ("opus".to_owned(), Some(ThinkingLevel::Xhigh)),
            ("fable".to_owned(), None),
        ]
    );
}

#[tokio::test]
async fn a_session_started_at_an_effort_of_its_own_doesnt_ask_for_claude_codes() {
    let fake = Fake::with_environment(HANDSHAKE_WITH_MODELS, &[("FAKE_CLAUDE_SETTINGS", SETTINGS)]);
    let settings = SpawnSettings {
        effort: Some(ThinkingLevel::Low),
        ..fake.settings()
    };
    let mut session = fake
        .backend()
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    let levels = default_levels(&session);
    session.stop().await.unwrap();

    assert!(
        levels.iter().all(|(_, level)| level.is_none()),
        "{levels:?}"
    );
    assert_eq!(fake.everything_written().len(), 1);
}

#[tokio::test]
async fn a_claude_without_get_settings_starts_all_the_same() {
    let fake = Fake::new(HANDSHAKE_WITH_MODELS);
    let mut session = fake.start().await;
    let levels = default_levels(&session);
    session.stop().await.unwrap();

    assert!(
        levels.iter().all(|(_, level)| level.is_none()),
        "{levels:?}"
    );
}

#[tokio::test]
async fn set_model_asks_the_cli_and_refuses_a_name_that_isnt_a_model() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
"#
    ));
    let mut session = fake.start().await;

    session.set_model(Some("opus")).await.unwrap();
    let refused = session.set_model(Some("--bare")).await;
    session.set_model(None).await.unwrap();
    session.stop().await.unwrap();

    assert!(
        matches!(refused, Err(SessionError::InvalidModel(ref name)) if name == "--bare"),
        "{refused:?}"
    );
    let requests: Vec<_> = fake.stdin()[1..]
        .iter()
        .map(|line| line["request"].clone())
        .collect();
    assert_eq!(
        requests,
        [
            json!({"subtype": "set_model", "model": "opus"}),
            json!({"subtype": "set_model"}),
        ]
    );
}

#[tokio::test]
async fn set_thinking_level_applies_the_effort_level_flag() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
<
> {{"type":"control_response","response":{{"subtype":"error","request_id":"{{{{request_id}}}}","error":"not now"}}}}
"#
    ));
    let mut session = fake.start().await;

    session
        .set_thinking_level(ThinkingLevel::Max)
        .await
        .unwrap();
    let refused = session.set_thinking_level(ThinkingLevel::Low).await;
    session.stop().await.unwrap();

    assert!(refused.is_err(), "{refused:?}");
    let requests: Vec<_> = fake.stdin()[1..]
        .iter()
        .map(|line| line["request"].clone())
        .collect();
    assert_eq!(
        requests,
        [
            json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": "max"}}),
            json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": "low"}}),
        ]
    );
}

#[tokio::test]
async fn a_title_arrives_without_holding_the_session() {
    let fake = Fake::with_environment(
        &format!(
            "{HANDSHAKE}<\n> {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s\"}}\n{}\n",
            result_line()
        ),
        &[("FAKE_CLAUDE_TITLE", "Sorting the receipts")],
    );
    let mut session = fake.start().await;

    let title = session.request_title("Sort my receipts").unwrap();
    session.send_user_message("Sort my receipts").await.unwrap();
    // The session goes on reading while the title is on its way.
    assert!(matches!(next(&mut session).await, Some(Event::Init(_))));
    let title = timeout(PATIENCE, title).await.expect("a title in time");
    session.stop().await.unwrap();

    assert_eq!(title.unwrap().as_deref(), Some("Sorting the receipts"));
    assert_eq!(
        fake.stdin()[1]["request"],
        json!({
            "subtype": "generate_session_title",
            "description": "Sort my receipts",
            "persist": true,
        })
    );
}

#[tokio::test]
async fn a_claude_without_titles_turns_the_request_down() {
    let fake = Fake::new(HANDSHAKE);
    let mut session = fake.start().await;

    let title = session.request_title("Sort my receipts").unwrap().await;
    session.stop().await.unwrap();

    assert!(
        matches!(title, Err(SessionError::Refused(ref message)) if message.contains("generate_session_title")),
        "{title:?}"
    );
}

#[tokio::test]
async fn a_title_the_process_ended_before_answering_ends_as_exited() {
    // It exits without reading the request, and leaves something running
    // that holds its stdout open past the stop.
    let fake = Fake::with_environment(
        &format!("{HANDSHAKE}run sleep 10 2>/dev/null &\nexit 0\n"),
        &[("FAKE_CLAUDE_TITLE", "Sorting the receipts")],
    );
    let mut session = fake.start().await;

    let title = session.request_title("Sort my receipts").unwrap();
    session.stop().await.unwrap();
    let title = timeout(PATIENCE, title).await.expect("an answer in time");

    assert!(matches!(title, Err(SessionError::Exited)), "{title:?}");
}

#[tokio::test]
async fn the_mcp_servers_arrive_with_how_each_is_reached() {
    let status = json!({"mcpServers": [
        {"name": "plugin:hm:mailspring", "status": "connected", "scope": "dynamic",
         "source": "plugin", "config": {"type": "http", "url": "http://127.0.0.1:2587/mcp"},
         "tools": [{"name": "list_threads"}]}
    ]})
    .to_string();
    let fake = Fake::with_environment(HANDSHAKE, &[("FAKE_CLAUDE_MCP_STATUS", status.as_str())]);
    let mut session = fake.start().await;

    let servers = timeout(PATIENCE, session.request_mcp_status().unwrap())
        .await
        .expect("an answer in time")
        .unwrap();
    session.stop().await.unwrap();

    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].name, "plugin:hm:mailspring");
    assert_eq!(servers[0].state, McpServerState::Connected);
    assert_eq!(
        servers[0].config,
        McpServerConfig::Http {
            url: "http://127.0.0.1:2587/mcp".to_owned()
        }
    );
    assert_eq!(servers[0].tools[0].name, "list_threads");
    assert_eq!(fake.stdin()[1]["request"], json!({"subtype": "mcp_status"}));
}

#[tokio::test]
async fn a_claude_without_mcp_status_turns_the_request_down() {
    let fake = Fake::new(HANDSHAKE);
    let mut session = fake.start().await;

    let servers = session.request_mcp_status().unwrap().await;
    session.stop().await.unwrap();

    assert!(
        matches!(servers, Err(SessionError::Refused(ref message)) if message.contains("mcp_status")),
        "{servers:?}"
    );
}

#[tokio::test]
/// Confirms the Session delivers stream events while an interrupt control response is pending.
async fn events_keep_arriving_while_an_interrupt_waits_for_its_answer() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
> {{"type":"user","message":{{"role":"user","content":"[Request interrupted by user]"}}}}
> {{"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"s"}}
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
"#
    ));
    let mut session = fake.start().await;

    timeout(PATIENCE, session.interrupt())
        .await
        .expect("the interrupt is answered")
        .unwrap();

    assert!(matches!(next(&mut session).await, Some(Event::User(_))));
    assert!(matches!(next(&mut session).await, Some(Event::Failure(_))));
    assert!(matches!(next(&mut session).await, Some(Event::Result(_))));
}

#[tokio::test]
async fn a_control_request_the_session_does_not_support_is_turned_down() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}> {{"type":"control_request","request_id":"ask-1","request":{{"subtype":"elicitation","message":"?"}}}}
<
{}
"#,
        result_line()
    ));
    let mut session = fake.start().await;

    // It arrives raw, for the record, and the turn goes on.
    let Some(Event::Unknown(raw)) = next(&mut session).await else {
        panic!("the request wasn't handed on");
    };
    assert_eq!(raw["request"]["subtype"], "elicitation");
    assert!(matches!(next(&mut session).await, Some(Event::Result(_))));
    session.stop().await.unwrap();

    let answer = &fake.stdin()[1];
    assert_eq!(answer["response"]["subtype"], "error");
    assert_eq!(answer["response"]["request_id"], "ask-1");
}

#[tokio::test]
async fn a_permission_request_the_session_cannot_read_is_answered_anyway() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}> {{"type":"control_request","request_id":"perm-7","request":{{"subtype":"can_use_tool","input":{{}}}}}}
<
"#
    ));
    let mut session = fake.start().await;

    assert!(matches!(next(&mut session).await, Some(Event::Unknown(_))));
    session.stop().await.unwrap();

    let answer = &fake.stdin()[1];
    assert_eq!(answer["response"]["subtype"], "error");
    assert_eq!(answer["response"]["request_id"], "perm-7");
}

#[tokio::test]
async fn answering_a_permission_request_after_the_process_exits_says_it_exited() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}> {{"type":"control_request","request_id":"perm-3","request":{{"subtype":"can_use_tool","tool_name":"Write","input":{{}}}}}}
exit 0
"#
    ));
    let mut session = fake.start().await;
    let Some(Event::PermissionRequest(request)) = next(&mut session).await else {
        panic!("no permission request");
    };
    assert!(next(&mut session).await.is_none());

    let answered = session
        .answer_permission(&request.id, PermissionDecision::allow())
        .await;

    assert!(
        matches!(answered, Err(SessionError::Exited)),
        "{answered:?}"
    );
}

#[tokio::test]
async fn a_process_that_exits_while_starting_reports_its_code_and_stderr() {
    let fake = Fake::new("stderr error: unknown option '--frobnicate'\nexit 3\n");

    let started = fake
        .backend()
        .start(&fake.settings(), SessionStart::new_session())
        .await;

    let Err(StartError::Exited { code, stderr }) = started else {
        panic!("{started:?}");
    };
    assert_eq!(code, Some(3));
    assert!(stderr.contains("--frobnicate"), "{stderr:?}");
}

#[tokio::test]
async fn a_missing_working_directory_is_reported_before_anything_runs() {
    let fake = Fake::new(HANDSHAKE);
    let settings = SpawnSettings::new(fake.directory.path().join("missing"));

    let started = fake
        .backend()
        .start(&settings, SessionStart::new_session())
        .await;

    assert!(
        matches!(started, Err(StartError::WorkingDirectory { .. })),
        "{started:?}"
    );
    assert!(!fake.directory.path().join("arguments").exists());
}

#[tokio::test]
async fn a_program_that_does_not_exist_is_a_spawn_error() {
    let fake = Fake::new(HANDSHAKE);
    let backend = CliBackend::new(Cli::at(PathBuf::from("/nonexistent/claude")));

    let started = backend
        .start(&fake.settings(), SessionStart::new_session())
        .await;

    assert!(
        matches!(started, Err(StartError::Spawn { .. })),
        "{started:?}"
    );
}

#[tokio::test]
async fn once_the_process_is_gone_events_end_and_requests_fail() {
    let fake = Fake::new(&format!("{HANDSHAKE}exit 4\n"));
    let mut session = fake.start().await;

    assert!(next(&mut session).await.is_none());
    // stdout closes a moment before the process can be reaped.
    timeout(PATIENCE, async {
        while !session.has_exited() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the process exited");
    assert!(matches!(
        session.interrupt().await,
        Err(SessionError::Exited)
    ));
    assert!(matches!(
        session.send_user_message("anyone?").await,
        Err(SessionError::Exited)
    ));
    assert_eq!(session.stop().await.unwrap().code, Some(4));
}

#[tokio::test]
async fn a_process_that_ignores_the_end_of_its_input_is_killed() {
    let fake = Fake::new(&format!("{HANDSHAKE}sleep 60\n"));
    let mut session = fake.start().await;

    let exit = timeout(PATIENCE, session.stop())
        .await
        .expect("stopped in time")
        .unwrap();

    assert_eq!(exit.code, None);
}

#[tokio::test]
async fn terminating_a_busy_process_ends_it_at_once() {
    let fake = Fake::new(&format!("{HANDSHAKE}sleep 60\n"));
    let mut session = fake.start().await;
    let started = Instant::now();

    let exit = timeout(PATIENCE, session.terminate())
        .await
        .expect("terminated in time")
        .unwrap();

    assert_eq!(exit.code, None);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "took {:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn a_process_that_ignores_terminate_is_killed_after_the_grace() {
    let fake = Fake::new(&format!(
        "{HANDSHAKE}ignore-term\n> {{\"type\":\"system\",\"subtype\":\"status\"}}\nsleep 60\n"
    ));
    let mut session = fake.start().await;
    // The trap is set once the line after it arrives.
    assert!(matches!(next(&mut session).await, Some(Event::System(_))));
    let started = Instant::now();

    let exit = timeout(PATIENCE, session.terminate())
        .await
        .expect("killed in time")
        .unwrap();

    assert_eq!(exit.code, None);
    assert!(
        started.elapsed() >= Duration::from_secs(2),
        "took {:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn the_cli_reports_its_version_and_login() {
    let fake = Fake::with_environment("", &[("FAKE_CLAUDE_VERSION", "2.0.1")]);
    let cli = fake.cli();

    let version = cli.check_version().await.unwrap();

    assert_eq!(version, CliVersion::new(2, 0, 1));
    assert!(!is_tested(version));
    assert_eq!(cli.login_status().await.unwrap(), LoginStatus::LoggedIn);
    let logged_out = Fake::with_environment("", &[("FAKE_CLAUDE_LOGGED_IN", "0")]);
    assert_eq!(
        logged_out.cli().login_status().await.unwrap(),
        LoginStatus::LoggedOut
    );
}

#[tokio::test]
async fn the_sessions_environment_goes_on_top_of_claudes_own() {
    let fake = Fake::new(&format!("{HANDSHAKE}run env > ../environment\n"));
    assert!(std::env::var_os("HOME").is_some(), "the test needs a HOME");
    let settings = SpawnSettings {
        environment: vec![
            (
                "CLAUDE_CODE_QUESTION_PREVIEW_FORMAT".into(),
                Some("plain".into()),
            ),
            ("CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR".into(), None),
            ("HOME".into(), None),
            ("ENSEMBLR_SESSION_VARIABLE".into(), Some("set".into())),
        ],
        ..fake.settings()
    };

    let mut session = fake
        .backend()
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    session.stop().await.unwrap();

    let environment = fs::read_to_string(fake.directory.path().join("environment")).unwrap();
    let lines: Vec<&str> = environment.lines().collect();
    assert!(lines.contains(&"CLAUDE_CODE_QUESTION_PREVIEW_FORMAT=plain"));
    assert!(lines.contains(&"ENSEMBLR_SESSION_VARIABLE=set"));
    assert!(lines.contains(&"CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD=1"));
    for removed in ["CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR=", "HOME="] {
        assert!(
            !lines.iter().any(|line| line.starts_with(removed)),
            "{removed} in {lines:?}"
        );
    }
}

#[tokio::test]
async fn a_branch_resumes_the_session_it_forks_under_the_new_id() {
    let fake = Fake::new(HANDSHAKE);
    let from = SessionStart::new_session().session_id();
    let new = SessionStart::new_session().session_id();
    let at = BranchPoint("5704ac0f-51c0-4575-b5ec-ff3a8c43ee1b".to_owned());

    let mut session = fake
        .backend()
        .branch(&fake.settings(), from, at, new)
        .await
        .unwrap();
    assert_eq!(session.session_id(), new);
    session.stop().await.unwrap();

    let arguments = fake.arguments();
    for expected in [
        format!("--resume={from}"),
        "--fork-session".to_owned(),
        format!("--session-id={new}"),
        "--resume-session-at=5704ac0f-51c0-4575-b5ec-ff3a8c43ee1b".to_owned(),
    ] {
        assert!(arguments.contains(&expected), "{expected} in {arguments:?}");
    }
}

#[tokio::test]
async fn a_replayed_prompt_names_the_last_message_before_it_as_its_branch_point() {
    let fake = Fake::with_environment(
        &format!(
            r#"{HANDSHAKE}<
> {{"type":"assistant","message":{{"content":[{{"type":"text","text":"pong"}}]}},"parent_tool_use_id":null,"uuid":"answer-1"}}
{}
<
"#,
            result_line()
        ),
        &[("FAKE_CLAUDE_REPLAY", "1")],
    );
    let mut session = fake.start().await;

    session.send_user_message("ping").await.unwrap();
    let mut points = Vec::new();
    loop {
        match next(&mut session).await.unwrap() {
            Event::User(user) if user.is_replay() => {
                points.push(user.branch_point().map(str::to_owned));
                if points.len() == 2 {
                    break;
                }
            }
            Event::Result(_) => session.send_user_message("again").await.unwrap(),
            _ => {}
        }
    }

    assert_eq!(points, [None, Some("answer-1".to_owned())]);
}

/// Returns the fake `claude`'s refusal to resume another account's session:
/// its `result` line and the reason in it.
fn other_account_refusal() -> (&'static str, String) {
    let line = include_str!("fixtures/resume-other-account.jsonl").trim();
    let result: Value = serde_json::from_str(line).unwrap();
    (line, result["errors"][0].as_str().unwrap().to_owned())
}

#[tokio::test]
async fn a_refused_resume_of_another_accounts_session_ends_with_claude_codes_reason() {
    let (stdout, reason) = other_account_refusal();
    let said_twice = format!("stderr {reason}\nstderr a warning about connectors\n");
    let start = SessionStart::Resume(SessionStart::new_session().session_id());

    for stderr in [said_twice.as_str(), ""] {
        let fake = Fake::new(&format!("> {stdout}\n{stderr}exit 1\n"));

        let refused = fake.backend().start(&fake.settings(), start).await;

        let Err(refused) = refused else {
            panic!("{refused:?}")
        };
        assert!(resume_refused(&refused), "{refused:?}");
        assert!(!session_not_found(&refused), "{refused:?}");
        assert!(
            refused.to_string().ends_with(&format!("{reason})")),
            "{refused}"
        );
        let StartError::Exited { stderr, .. } = refused else {
            panic!("{refused:?}")
        };
        assert_eq!(stderr.matches(&reason).count(), 1, "{stderr}");
    }
}

#[tokio::test]
async fn a_refusal_among_several_errors_is_the_one_the_message_ends_with() {
    let (stdout, reason) = other_account_refusal();
    let mut result: Value = serde_json::from_str(stdout).unwrap();
    result["errors"] = serde_json::json!([
        format!("{reason}\na note after the refusal"),
        "a hook failed to run"
    ]);
    let fake = Fake::new(&format!("> {result}\nexit 1\n"));
    let start = SessionStart::Resume(SessionStart::new_session().session_id());

    let refused = fake.backend().start(&fake.settings(), start).await;

    let Err(refused) = refused else {
        panic!("{refused:?}")
    };
    assert!(resume_refused(&refused), "{refused:?}");
    assert!(
        refused.to_string().ends_with(&format!("{reason})")),
        "{refused}"
    );
    let StartError::Exited { stderr, .. } = refused else {
        panic!("{refused:?}")
    };
    assert!(stderr.contains("a hook failed to run"), "{stderr}");
}

#[tokio::test]
async fn a_refusal_printed_only_on_stderr_is_still_the_line_the_message_ends_with() {
    let (_, reason) = other_account_refusal();
    let fake = Fake::new(&format!(
        "stderr {reason}\nstderr a warning about connectors\nexit 1\n"
    ));
    let start = SessionStart::Resume(SessionStart::new_session().session_id());

    let refused = fake.backend().start(&fake.settings(), start).await;

    let Err(refused) = refused else {
        panic!("{refused:?}")
    };
    assert!(resume_refused(&refused), "{refused:?}");
    assert!(
        refused.to_string().ends_with(&format!("{reason})")),
        "{refused}"
    );
    let StartError::Exited { stderr, .. } = refused else {
        panic!("{refused:?}")
    };
    assert!(stderr.contains("a warning about connectors"), "{stderr}");
}

#[tokio::test]
async fn resuming_a_conversation_claude_code_doesnt_have_fails_as_not_found() {
    let stdout = include_str!("fixtures/resume-not-found.jsonl").trim();
    let stderr = include_str!("fixtures/resume-not-found.stderr").trim();
    let fake = Fake::new(&format!("> {stdout}\nstderr {stderr}\nexit 1\n"));
    let other = Fake::new("stderr error: unknown option '--frobnicate'\nexit 3\n");
    let start = SessionStart::Resume(SessionStart::new_session().session_id());

    let missing = fake.backend().start(&fake.settings(), start).await;
    let failed = other.backend().start(&other.settings(), start).await;

    let Err(missing) = missing else {
        panic!("{missing:?}")
    };
    assert!(session_not_found(&missing), "{missing:?}");
    let Err(failed) = failed else {
        panic!("{failed:?}")
    };
    assert!(!session_not_found(&failed), "{failed:?}");
    assert!(!resume_refused(&failed), "{failed:?}");
    assert!(!session_not_found(&StartError::NotLoggedIn));
}

/// Phase 11, D9: a session started with `gate_tool_calls` registers the
/// `PreToolUse` hook, hands each `hook_callback` on as a gate, and answers
/// a pass with `{}` and a refusal that interrupts with `continue: false`.
#[tokio::test]
async fn a_gated_session_hands_each_hook_callback_on_and_answers_it() {
    let callbacks = include_str!("fixtures/hook-callback.jsonl");
    let mut scenario = format!("{HANDSHAKE}<\n");
    for line in callbacks.lines().take(2) {
        writeln!(scenario, "> {line}\n<").unwrap();
    }
    writeln!(scenario, "{}", result_line()).unwrap();
    let fake = Fake::new(&scenario);
    let settings = SpawnSettings {
        gate_tool_calls: true,
        ..fake.settings()
    };
    let mut session = fake
        .backend()
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    session.send_user_message("look around").await.unwrap();
    let mut answers = [
        PermissionDecision::allow(),
        PermissionDecision::Deny {
            message: "Plan Mode is on.".to_owned(),
            interrupt: true,
        },
    ]
    .into_iter();
    let mut tools = Vec::new();
    while let Some(event) = next(&mut session).await {
        match event {
            Event::ToolGate(gate) => {
                tools.push(gate.tool_name.clone());
                let answer = answers.next().unwrap();
                session.answer_permission(&gate.id, answer).await.unwrap();
            }
            Event::Result(_) => break,
            _ => {}
        }
    }
    session.stop().await.unwrap();

    assert_eq!(tools, ["Read", "Bash"]);
    let written = fake.stdin();
    assert_eq!(
        written[0]["request"]["hooks"]["PreToolUse"][0]["hookCallbackIds"],
        json!(["ensemblr-gate"])
    );
    let answers: Vec<&Value> = written
        .iter()
        .filter(|line| line["type"] == "control_response")
        .map(|line| &line["response"]["response"])
        .collect();
    assert_eq!(answers[0], &json!({}));
    assert_eq!(answers[1]["continue"], false);
    assert_eq!(
        answers[1]["hookSpecificOutput"]["permissionDecisionReason"],
        "Plan Mode is on."
    );
}

#[tokio::test]
async fn a_gated_shell_asks_about_skill_commands_and_every_bash_call() {
    let skill = json!({"type": "control_request", "request_id": "skill-1", "request": {
        "subtype": "hook_callback",
        "callback_id": "ensemblr-gate",
        "input": {
            "hook_event_name": "PreSkillShellCommand",
            "tool_name": "Bash",
            "tool_input": {"command": "git status"},
            "tool_use_id": "skill-shell-1",
            "command_name": "probe",
            "invoked_by": "user",
        },
    }});
    let bash = include_str!("fixtures/hook-callback.jsonl")
        .lines()
        .nth(1)
        .unwrap();
    let scenario = format!(
        "{HANDSHAKE}<\n> {skill}\n<\n> {bash}\n<\n{}\n",
        result_line()
    );
    let fake = Fake::with_environment(&scenario, &[("FAKE_CLAUDE_VERSION", "2.1.332")]);
    let settings = SpawnSettings {
        gate_tool_calls: true,
        gate_shell: true,
        ..fake.settings()
    };
    let mut session = fake
        .backend()
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    session.send_user_message("/probe").await.unwrap();
    let mut skills = Vec::new();
    while let Some(event) = next(&mut session).await {
        match event {
            Event::ToolGate(gate) => {
                skills.push(skill_command(&gate).map(str::to_owned));
                let answer = PermissionDecision::allow();
                session.answer_permission(&gate.id, answer).await.unwrap();
            }
            Event::Result(_) => break,
            _ => {}
        }
    }
    session.stop().await.unwrap();

    assert_eq!(skills, [Some("probe".to_owned()), None]);
    let written = fake.stdin();
    assert_eq!(
        written[0]["request"]["hooks"]["PreSkillShellCommand"][0]["hookCallbackIds"],
        json!(["ensemblr-gate"])
    );
    let answers: Vec<&Value> = written
        .iter()
        .filter(|line| line["type"] == "control_response")
        .map(|line| &line["response"]["response"])
        .collect();
    assert_eq!(answers[0], &json!({}));
    assert_eq!(
        answers[1]["hookSpecificOutput"]["permissionDecision"],
        "ask"
    );
    assert!(
        !fake
            .arguments()
            .iter()
            .any(|flag| flag.starts_with("--settings"))
    );
}

#[tokio::test]
async fn an_older_cli_gets_the_ask_rule_back() {
    let fake = Fake::new(HANDSHAKE);
    let settings = SpawnSettings {
        gate_tool_calls: true,
        gate_shell: true,
        ..fake.settings()
    };
    let mut session = fake
        .backend()
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    session.stop().await.unwrap();

    let written = fake.stdin();
    assert_eq!(
        written[0]["request"]["hooks"].get("PreSkillShellCommand"),
        None
    );
    let settings: Vec<Value> = fake
        .arguments()
        .iter()
        .filter_map(|argument| argument.strip_prefix("--settings="))
        .map(|settings| serde_json::from_str(settings).unwrap())
        .collect();
    assert_eq!(
        settings,
        [json!({
            "permissions": {"ask": ["Bash"]},
            "sandbox": {"autoAllowBashIfSandboxed": false},
        })]
    );
}

#[tokio::test]
async fn stale_background_controls_do_not_reach_claude() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}> {{"type":"system","subtype":"background_tasks_changed","tasks":[{{"task_id":"shell","run_id":"run-1","task_type":"local_bash","description":"First shell"}}]}}
<
> {{"type":"system","subtype":"background_tasks_changed","tasks":[{{"task_id":"shell","run_id":"run-2","task_type":"local_bash","description":"Replacement shell"}}]}}
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{"output":"replacement","total_bytes":11,"truncated":false}}}}}}
<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
"#
    ));
    let mut session = fake.start().await;
    assert!(matches!(
        next(&mut session).await,
        Some(Event::Background(ensemblr_harness::Background::Snapshot(tasks)))
            if tasks.first().and_then(|task| task.run_id.as_deref()) == Some("run-1")
    ));
    let output = session
        .request_background_output_run("shell", Some("run-1"))
        .unwrap();
    assert!(matches!(output.await, Err(SessionError::BackgroundRunGone)));
    assert!(matches!(
        session.request_background_output_run("shell", Some("run-1")),
        Err(SessionError::BackgroundRunGone)
    ));
    assert_eq!(
        session
            .stop_background_run("shell", Some("run-1"))
            .await
            .unwrap(),
        BackgroundStop::RunGone
    );
    assert_eq!(
        session
            .stop_background_run("shell", Some("run-2"))
            .await
            .unwrap(),
        BackgroundStop::Sent
    );
    let written = fake.stdin();
    let controls = written
        .iter()
        .filter_map(|line| line["request"]["subtype"].as_str())
        .collect::<Vec<_>>();
    assert_eq!(controls, ["initialize", "get_task_output", "stop_task"]);
}

#[tokio::test]
async fn a_move_reports_a_match_a_miss_and_a_refusal() {
    let reply = |body: &str| {
        format!(
            r#"<
> {{"type":"control_response","response":{{{body},"request_id":"{{{{request_id}}}}"}}}}
"#
        )
    };
    let fake = Fake::new(&format!(
        "{HANDSHAKE}{}{}{}",
        reply(r#""subtype":"success","response":{"backgrounded":true}"#),
        reply(r#""subtype":"success","response":{"backgrounded":false}"#),
        reply(r#""subtype":"error","error":"not now""#),
    ));
    let mut session = fake.start().await;

    assert!(session.move_to_background("toolu_1").await.unwrap());
    assert!(!session.move_to_background("toolu_2").await.unwrap());
    assert!(matches!(
        session.move_to_background("toolu_3").await,
        Err(SessionError::Refused(reason)) if reason == "not now"
    ));

    let moves: Vec<Value> = fake
        .stdin()
        .into_iter()
        .filter(|line| line["request"]["subtype"] == "background_tasks")
        .map(|line| line["request"]["tool_use_id"].clone())
        .collect();
    assert_eq!(
        moves,
        [json!("toolu_1"), json!("toolu_2"), json!("toolu_3")]
    );
}

#[tokio::test]
async fn an_interrupt_before_the_run_starts_is_sent_again_when_it_does() {
    let fake = Fake::new(&format!(
        r#"{HANDSHAKE}<
<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
> {{"type":"result","subtype":"success","session_id":"{{{{session_id}}}}"}}
"#
    ));
    let mut session = fake.start().await;
    session.send_user_message("first").await.unwrap();
    session.interrupt().await.unwrap();
    assert!(matches!(next(&mut session).await, Some(Event::Init(_))));
    assert!(matches!(next(&mut session).await, Some(Event::Result(_))));
    session.stop().await.unwrap();
    assert_eq!(
        fake.stdin()
            .iter()
            .filter(|line| line["request"]["subtype"] == "interrupt")
            .count(),
        2
    );
}

#[tokio::test]
async fn an_interrupt_isnt_repeated_after_a_new_message_or_in_the_next_run() {
    for next_message in [false, true] {
        let fake = Fake::new(&format!(
            r#"{HANDSHAKE}<
<
> {{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{}}}}}}
{}
> {{"type":"system","subtype":"init","session_id":"{{{{session_id}}}}"}}
> {{"type":"result","subtype":"success","session_id":"{{{{session_id}}}}"}}
"#,
            if next_message {
                "<"
            } else {
                "> {\"type\":\"result\",\"subtype\":\"success\",\"session_id\":\"{{session_id}}\"}"
            }
        ));
        let mut session = fake.start().await;
        session.send_user_message("first").await.unwrap();
        session.interrupt().await.unwrap();
        if next_message {
            session.send_user_message("second").await.unwrap();
        } else {
            assert!(matches!(next(&mut session).await, Some(Event::Result(_))));
        }
        assert!(matches!(next(&mut session).await, Some(Event::Init(_))));
        assert!(matches!(next(&mut session).await, Some(Event::Result(_))));
        session.stop().await.unwrap();
        assert_eq!(
            fake.stdin()
                .iter()
                .filter(|line| line["request"]["subtype"] == "interrupt")
                .count(),
            1
        );
    }
}

#[tokio::test]
async fn native_memory_off_overrides_the_callers_environment() {
    for value in [Some("0"), None] {
        let fake = Fake::new(HANDSHAKE);
        let settings = SpawnSettings {
            native_memory: false,
            environment: vec![(
                "CLAUDE_CODE_DISABLE_AUTO_MEMORY".into(),
                value.map(Into::into),
            )],
            wrapper: Some(Wrapper {
                program: "/bin/sh".into(),
                arguments: vec![
                    "-c".into(),
                    r#"[ "$CLAUDE_CODE_DISABLE_AUTO_MEMORY" = 1 ] || exit 71; exec "$@""#.into(),
                    "memory-check".into(),
                ],
                environment: Vec::new(),
            }),
            ..fake.settings()
        };
        let mut session = fake
            .backend()
            .start(&settings, SessionStart::new_session())
            .await
            .unwrap();
        session.stop().await.unwrap();
        let arguments = fake.arguments();
        let extra = arguments
            .iter()
            .find_map(|arg| arg.strip_prefix("--settings="))
            .unwrap();
        let value: Value = serde_json::from_str(extra).unwrap();
        assert_eq!(value["autoMemoryEnabled"], false);
        assert_eq!(value["env"]["CLAUDE_CODE_DISABLE_AUTO_MEMORY"], "1");
    }
}
