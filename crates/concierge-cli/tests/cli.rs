//! The `concierge` binary against an in-process daemon running the fake
//! `claude` from phase 2 (`crates/concierge-claude/tests/support/fake-claude`).
//! Its stdin is never a terminal here, so it never asks anything.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Output, Stdio};
use std::time::Duration;

use concierge_claude::Cli;
use concierge_client::{Client, NewTaskDefaults, TaskEvent, TaskSubscription, Update};
use concierge_core::{AccessLevel, ApprovalMode, Grant, TaskId, ThinkingLevel};
use concierge_daemon::{Config, Daemon};
use concierge_sandbox::Sandbox;
use tempfile::TempDir;
use tokio::process::Command;
use tokio::time::timeout;

const FAKE_CLAUDE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../concierge-claude/tests/support/fake-claude"
);

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// Every session starts with the `initialize` handshake.
const HANDSHAKE: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
"#;

/// Reads the user's message, then streams "Hello" in two pieces and ends
/// the turn.
const REPLY: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"message_start","message":{"id":"m1","content":[]}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"lo"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Hello"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#;

/// Reads the user's message and starts answering, then never finishes.
const STALLS: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"message_start","message":{"id":"m1","content":[]}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Thinking"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

/// A daemon on a temporary socket whose `claude` plays one scenario.
struct Harness {
    directory: TempDir,
    daemon: Option<Daemon>,
}

impl Harness {
    fn start(scenario: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name).display().to_string();
        fs::write(path("scenario"), scenario).unwrap();
        fs::create_dir(path("home")).unwrap();
        let mut wrapper = String::from("#!/bin/sh\n");
        for (name, value) in [
            ("FAKE_CLAUDE_SCENARIO", path("scenario")),
            ("FAKE_CLAUDE_ARGS", path("arguments")),
            ("FAKE_CLAUDE_STDIN", path("stdin")),
            // The daemon passes --replay-user-messages and counts turns by
            // the replays, as the real claude sends them.
            ("FAKE_CLAUDE_REPLAY", "1".to_owned()),
        ] {
            writeln!(wrapper, "{name}='{value}'; export {name}").unwrap();
        }
        writeln!(wrapper, "exec /bin/sh '{FAKE_CLAUDE}' \"$@\"").unwrap();
        fs::write(path("claude"), wrapper).unwrap();
        fs::set_permissions(path("claude"), fs::Permissions::from_mode(0o755)).unwrap();

        let mut harness = Self {
            directory,
            daemon: None,
        };
        let config = Config::new(
            harness.socket(),
            harness.directory.path(),
            harness.directory.path().join("home"),
            Some(Cli::at(harness.directory.path().join("claude"))),
        )
        // Never run: no test here starts a `claude` below Full access.
        .with_sandbox(Ok(Sandbox::new(
            "/nowhere/bwrap".into(),
            "/nowhere/init".into(),
        )));
        harness.daemon = Some(Daemon::start(config).unwrap());
        harness
    }

    fn socket(&self) -> PathBuf {
        self.directory
            .path()
            .join("run")
            .join("concierge")
            .join("daemon.sock")
    }

    async fn client(&self) -> Client {
        Client::connect(self.socket(), "concierge-cli tests")
            .await
            .unwrap()
    }

    /// Runs `concierge` with `arguments` against this daemon, stdin closed.
    async fn concierge(&self, arguments: &[&str]) -> Output {
        self.concierge_with(&[], arguments).await
    }

    /// Runs `concierge` with `arguments` and the environment variables in
    /// `environment` against this daemon, stdin closed.
    async fn concierge_with(&self, environment: &[(&str, &str)], arguments: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_concierge"));
        command
            .arg("--socket")
            .arg(self.socket())
            .args(arguments)
            .envs(environment.iter().copied())
            .stdin(Stdio::null())
            .kill_on_drop(true);
        timeout(PATIENCE, command.output()).await.unwrap().unwrap()
    }

    /// The user messages every `claude` has read.
    fn user_messages_sent(&self) -> usize {
        fs::read_to_string(self.directory.path().join("stdin"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.contains(r#""type":"user""#))
            .count()
    }

    async fn stop(mut self) {
        let daemon = self.daemon.take().unwrap();
        timeout(PATIENCE, daemon.shutdown()).await.unwrap();
    }
}

/// Starts a Task, sends it `text`, and waits for `stop` to pick out an
/// update.
async fn task_with_message(
    client: &Client,
    text: &str,
    stop: impl Fn(&Update) -> bool,
) -> (TaskId, TaskSubscription) {
    task_with_attachments(client, text, Vec::new(), stop).await
}

/// [`task_with_message`] with `attachments` on the message.
async fn task_with_attachments(
    client: &Client,
    text: &str,
    attachments: Vec<PathBuf>,
    stop: impl Fn(&Update) -> bool,
) -> (TaskId, TaskSubscription) {
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, text, attachments)
        .await
        .unwrap();
    loop {
        let event = timeout(PATIENCE, subscription.next())
            .await
            .unwrap()
            .unwrap();
        if let TaskEvent::Update(update) = event
            && stop(&update)
        {
            return (task.id, subscription);
        }
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_prints_only_the_answer_on_stdout_and_the_task_on_stderr() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness.concierge(&["chat", "hello"]).await;

    let stderr = text(&output.stderr);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(text(&output.stdout), "Hello\n");
    let task = stderr
        .lines()
        .find_map(|line| line.strip_prefix("Task "))
        .unwrap_or_else(|| panic!("no Task line in {stderr:?}"));
    assert!(task.parse::<TaskId>().is_ok(), "{stderr:?}");
    harness.stop().await;
}

/// Reads the user's message; Claude starts two Subagents and ends its
/// turn while they run; each reads a file and answers; then, as
/// `subagents.jsonl` recorded, Claude Code starts a turn for each report.
const WITH_SUBAGENTS: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"m1","content":[{"type":"tool_use","id":"toolu_a","name":"Agent","input":{"description":"Read alpha","subagent_type":"general-purpose","prompt":"Read a.txt"}}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"assistant","message":{"id":"m2","content":[{"type":"tool_use","id":"toolu_b","name":"Agent","input":{"description":"Read beta","subagent_type":"general-purpose","prompt":"Read b.txt"}}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"system","subtype":"task_started","task_id":"a1","tool_use_id":"toolu_a","description":"Read alpha","task_type":"local_agent","session_id":"{{session_id}}"}
> {"type":"system","subtype":"task_started","task_id":"a2","tool_use_id":"toolu_b","description":"Read beta","task_type":"local_agent","session_id":"{{session_id}}"}
> {"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_a","content":"Async agent launched successfully."}]},"tool_use_result":{"status":"async_launched"},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_b","content":"Async agent launched successfully."}]},"tool_use_result":{"status":"async_launched"},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"assistant","message":{"id":"m3","content":[{"type":"text","text":"Started them."}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Started them.","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"m4","content":[{"type":"tool_use","id":"toolu_r","name":"Read","input":{"file_path":"/tmp/a.txt"}}]},"session_id":"{{session_id}}","parent_tool_use_id":"toolu_a"}
> {"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_r","content":"alpha"}]},"session_id":"{{session_id}}","parent_tool_use_id":"toolu_a"}
> {"type":"assistant","message":{"id":"m5","content":[{"type":"text","text":"It says alpha"}]},"session_id":"{{session_id}}","parent_tool_use_id":"toolu_a"}
> {"type":"assistant","message":{"id":"m6","content":[{"type":"text","text":"It says beta"}]},"session_id":"{{session_id}}","parent_tool_use_id":"toolu_b"}
> {"type":"system","subtype":"task_notification","task_id":"a1","tool_use_id":"toolu_a","status":"completed","summary":"It says alpha","session_id":"{{session_id}}"}
> {"type":"system","subtype":"task_notification","task_id":"a2","tool_use_id":"toolu_b","status":"completed","summary":"It says beta","session_id":"{{session_id}}"}
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"m7","content":[{"type":"text","text":"a.txt says alpha."}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"a.txt says alpha.","session_id":"{{session_id}}"}
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"assistant","message":{"id":"m8","content":[{"type":"text","text":"b.txt says beta."}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"b.txt says beta.","session_id":"{{session_id}}"}
"#;

#[tokio::test(flavor = "multi_thread")]
async fn chat_waits_for_its_subagents_reports_and_keeps_their_steps_off_stdout() {
    let harness = Harness::start(&format!("{HANDSHAKE}{WITH_SUBAGENTS}"));

    let output = harness.concierge(&["chat", "read both files"]).await;

    let stderr = text(&output.stderr);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        text(&output.stdout),
        "Started them.\na.txt says alpha.\nb.txt says beta.\n"
    );
    assert!(stderr.contains("• Agent Read alpha"), "{stderr}");
    assert!(stderr.contains("  • Read /tmp/a.txt"), "{stderr}");
    assert!(stderr.contains("  ↳ It says alpha"), "{stderr}");
    assert!(stderr.contains("(2 Subagents still working…)"), "{stderr}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_refuses_a_task_that_is_still_working_and_sends_nothing() {
    let harness = Harness::start(&format!("{HANDSHAKE}{STALLS}"));
    let client = harness.client().await;
    let (task, _subscription) = task_with_message(&client, "first", |update| {
        matches!(update, Update::Text { .. })
    })
    .await;

    let output = harness
        .concierge(&["chat", "--task", &task.to_string(), "second"])
        .await;

    let stderr = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        stderr.contains(&format!("concierge attach {task}")),
        "{stderr:?}"
    );
    assert_eq!(text(&output.stdout), "");
    assert_eq!(harness.user_messages_sent(), 1);
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn attach_to_an_idle_task_prints_its_history_and_exits() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let (task, _subscription) = task_with_message(&client, "hello", |update| {
        matches!(update, Update::TurnFinished { .. })
    })
    .await;

    let output = harness.concierge(&["attach", &task.to_string()]).await;

    assert!(output.status.success(), "{output:?}");
    assert_eq!(text(&output.stdout), "> hello\n\nHello\n");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn attach_to_a_task_that_does_not_exist_says_so_and_fails() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let missing = "0190f0e2-6c1e-7b1a-9f00-0000000000ee";

    let output = harness.concierge(&["attach", missing]).await;

    assert!(!output.status.success(), "{output:?}");
    assert!(
        text(&output.stderr).contains(&format!(
            "There's no Task {missing}; it was deleted or never existed."
        )),
        "{output:?}"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn attach_quotes_a_users_attachments_after_the_message() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let receipt = harness.directory.path().join("receipt.pdf");
    fs::write(&receipt, "%PDF").unwrap();
    let (task, _subscription) =
        task_with_attachments(&client, "File this", vec![receipt], |update| {
            matches!(update, Update::TurnFinished { .. })
        })
        .await;

    let output = harness.concierge(&["attach", &task.to_string()]).await;

    let stdout = text(&output.stdout);
    assert!(output.status.success(), "{output:?}");
    assert!(
        stdout.starts_with("> File this\n> (attachment /"),
        "{stdout:?}"
    );
    assert!(stdout.contains("receipt.pdf)\n\nHello\n"), "{stdout:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn attach_says_which_model_a_task_moved_to() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_model(task.id, Some("opus".to_owned()))
        .await
        .unwrap();
    client.set_model(task.id, None).await.unwrap();

    let output = harness.concierge(&["attach", &task.id.to_string()]).await;

    let stderr = text(&output.stderr);
    assert!(output.status.success(), "{output:?}");
    assert!(stderr.contains("(Model is now opus)\n"), "{stderr:?}");
    assert!(
        stderr.contains("(Model is now Claude Code's default)\n"),
        "{stderr:?}"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn access_changes_a_tasks_level_and_attach_says_so() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let id = task.id.to_string();

    let changed = harness.concierge(&["access", &id, "home"]).await;
    let attached = harness.concierge(&["attach", &id]).await;

    assert!(changed.status.success(), "{changed:?}");
    assert_eq!(
        text(&changed.stderr),
        format!(
            "Task {} is at Home access from its next message.\n",
            &id[..13]
        )
    );
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].access, AccessLevel::HomeAccess);
    assert!(
        text(&attached.stderr).contains("(Access level is now Home access)"),
        "{attached:?}"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn access_refuses_a_level_it_doesnt_know() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    let output = harness
        .concierge(&["access", &task.id.to_string(), "root"])
        .await;

    assert!(!output.status.success(), "{output:?}");
    assert!(text(&output.stderr).contains("possible values"));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_starts_a_new_task_in_the_approval_mode_last_chosen_unless_told_otherwise() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();
    client
        .set_approval_mode(first.id, ApprovalMode::Auto)
        .await
        .unwrap();

    let remembered = harness.concierge(&["chat", "hello"]).await;
    let told = harness.concierge(&["chat", "--ask", "hello"]).await;

    assert!(remembered.status.success(), "{remembered:?}");
    assert!(told.status.success(), "{told:?}");
    let new_task = |output: &Output| -> TaskId {
        text(&output.stderr)
            .lines()
            .find_map(|line| line.strip_prefix("Task "))
            .unwrap()
            .parse()
            .unwrap()
    };
    let tasks = client.list_tasks(true).await.unwrap();
    let mode_of = |task: TaskId| {
        tasks
            .iter()
            .find(|info| info.id == task)
            .unwrap()
            .approval_mode
    };
    assert_eq!(mode_of(new_task(&remembered)), ApprovalMode::Auto);
    assert_eq!(mode_of(new_task(&told)), ApprovalMode::Ask);
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_takes_an_access_level_only_for_a_new_task() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    let output = harness
        .concierge(&[
            "chat",
            "--task",
            &task.id.to_string(),
            "--access",
            "home",
            "hi",
        ])
        .await;

    assert!(!output.status.success(), "{output:?}");
    assert!(text(&output.stderr).contains("cannot be used with"));
    assert_eq!(harness.user_messages_sent(), 0);
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_made_on_the_command_line_takes_tasks_and_opens_its_instructions() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let folder = harness.directory.path().join("Taxes");
    fs::create_dir(&folder).unwrap();
    let folder = fs::canonicalize(folder).unwrap();
    let folder_text = folder.display().to_string();

    let created = harness
        .concierge(&["project", "create", "Taxes", "--folder", &folder_text])
        .await;
    let listed = harness.concierge(&["projects"]).await;
    let print = harness
        .concierge(&["project", "instructions", "taxes", "--print"])
        .await;
    // The editor gets the file as its last argument.
    let edited = harness
        .concierge_with(
            &[("VISUAL", "sh -c 'printf \"Answer in German.\" > \"$0\"'")],
            &["project", "instructions", "Taxes"],
        )
        .await;
    let chat = harness
        .concierge(&["chat", "--project", "Taxes", "--auto", "hello"])
        .await;
    let renamed = harness
        .concierge(&["project", "rename", "Taxes", "Taxes 2026"])
        .await;

    for output in [&created, &listed, &print, &edited, &chat, &renamed] {
        assert!(output.status.success(), "{output:?}");
    }
    assert!(text(&created.stdout).contains(&format!("  Taxes\n    {folder_text}\n")));
    assert!(text(&listed.stdout).contains("  Taxes\n"));
    let instructions = PathBuf::from(text(&print.stdout).trim_end());
    assert!(instructions.ends_with("CLAUDE.md"), "{instructions:?}");
    assert_eq!(
        fs::read_to_string(&instructions).unwrap(),
        "Answer in German."
    );
    assert_eq!(text(&chat.stdout), "Hello\n");
    assert!(text(&renamed.stdout).contains("  Taxes 2026\n"));
    let task = text(&chat.stderr)
        .lines()
        .find_map(|line| line.strip_prefix("Task ").map(str::to_owned))
        .unwrap();
    let outputs = harness.concierge(&["outputs", &task]).await;
    assert_eq!(text(&outputs.stdout), "No Outputs yet.\n");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automation_made_on_the_command_line_runs_from_the_terminal_command() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let made = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "Digest",
            "--prompt",
            "Say hello",
            "--auto",
            "--access",
            "full",
            "--terminal",
        ])
        .await;
    let listed = harness.concierge(&["automation", "list"]).await;
    let ran = harness.concierge(&["run", "digest", "--follow"]).await;

    assert!(made.status.success(), "{made:?}");
    assert!(
        text(&listed.stdout).contains("Digest  terminal command"),
        "{listed:?}"
    );
    assert!(ran.status.success(), "{ran:?}");
    assert!(text(&ran.stdout).contains("Hello"), "{ran:?}");
    let task = text(&ran.stderr)
        .lines()
        .find_map(|line| line.strip_prefix("Task ").map(str::to_owned))
        .unwrap();
    assert!(task.parse::<TaskId>().is_ok(), "{task:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_automation_with_a_name_gets_the_next_slug() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let create = || {
        harness.concierge(&[
            "automation",
            "create",
            "--name",
            "Digest",
            "--prompt",
            "Say hello",
            "--auto",
            "--access",
            "full",
            "--terminal",
        ])
    };

    let first = create().await;
    let second = create().await;
    let listed = harness.concierge(&["automation", "list"]).await;
    let shown = harness.concierge(&["automation", "runs", "digest-2"]).await;

    assert!(
        text(&first.stdout).contains("  digest  Digest  "),
        "{first:?}"
    );
    assert!(
        text(&second.stdout).contains("  digest-2  Digest  "),
        "{second:?}"
    );
    assert!(
        text(&listed.stdout).contains("  digest-2  Digest  "),
        "{listed:?}"
    );
    assert!(shown.status.success(), "{shown:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn run_refuses_an_automation_turned_off_until_it_is_turned_on_again() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let made = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "Digest",
            "--prompt",
            "Say hello",
            "--auto",
            "--access",
            "full",
            "--terminal",
        ])
        .await;
    assert!(made.status.success(), "{made:?}");

    let disabled = harness
        .concierge(&["automation", "disable", "digest"])
        .await;
    let listed = harness.concierge(&["automation", "list"]).await;
    let refused = harness.concierge(&["run", "Digest"]).await;
    let enabled = harness.concierge(&["automation", "enable", "Digest"]).await;
    let ran = harness.concierge(&["run", "Digest"]).await;

    assert!(disabled.status.success(), "{disabled:?}");
    assert!(
        text(&disabled.stdout).contains("Digest  terminal command  off"),
        "{disabled:?}"
    );
    assert!(
        text(&listed.stdout).contains("Digest  terminal command  off"),
        "{listed:?}"
    );
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(text(&refused.stderr).contains("is disabled"), "{refused:?}");
    assert!(enabled.status.success(), "{enabled:?}");
    assert!(
        text(&enabled.stdout).contains("Digest  terminal command  armed"),
        "{enabled:?}"
    );
    assert!(ran.status.success(), "{ran:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn run_refuses_an_automation_that_starts_from_something_else_and_run_now_starts_it() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let made = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "Receipts",
            "--prompt",
            "Say hello",
            "--auto",
            "--access",
            "full",
            "--schedule",
            "0 9 * * MON",
        ])
        .await;
    assert!(made.status.success(), "{made:?}");

    let refused = harness.concierge(&["run", "Receipts"]).await;
    let started = harness
        .concierge(&["automation", "run-now", "Receipts"])
        .await;

    let stderr = text(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(
        stderr.contains("a schedule") && stderr.contains("run-now"),
        "{stderr:?}"
    );
    assert!(started.status.success(), "{started:?}");
    let task = text(&started.stdout);
    assert!(task.trim().parse::<TaskId>().is_ok(), "{task:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn creating_an_automation_needs_a_trigger_and_refuses_a_bad_schedule() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let triggerless = harness
        .concierge(&["automation", "create", "--name", "A", "--prompt", "B"])
        .await;
    let two = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "A",
            "--prompt",
            "B",
            "--login",
            "--terminal",
        ])
        .await;
    let bad = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "A",
            "--prompt",
            "B",
            "--schedule",
            "whenever",
        ])
        .await;

    assert!(
        text(&triggerless.stderr).contains("--schedule"),
        "{triggerless:?}"
    );
    assert_eq!(two.status.code(), Some(2), "{two:?}");
    assert!(text(&bad.stderr).contains("cron"), "{bad:?}");
    assert_eq!(
        text(&harness.concierge(&["automation", "list"]).await.stdout)
            .lines()
            .count(),
        1
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_webhook_automation_shows_its_secret_and_a_new_one_after_rotating() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let made = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "Hook",
            "--prompt",
            "Say hello",
            "--auto",
            "--webhook",
        ])
        .await;
    assert!(made.status.success(), "{made:?}");

    let first = harness.concierge(&["automation", "secret", "Hook"]).await;
    let rotated = harness
        .concierge(&["automation", "secret", "Hook", "--rotate"])
        .await;
    let after = harness.concierge(&["automation", "secret", "Hook"]).await;
    let plain = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "Plain",
            "--prompt",
            "Hi",
            "--login",
        ])
        .await;
    let refused = harness.concierge(&["automation", "secret", "Plain"]).await;

    let secret = |output: &Output| {
        text(&output.stdout)
            .lines()
            .find_map(|line| line.strip_prefix("secret  ").map(str::to_owned))
            .unwrap_or_else(|| panic!("no secret in {output:?}"))
    };
    assert!(first.status.success(), "{first:?}");
    assert!(text(&first.stdout).contains("url     http://"), "{first:?}");
    assert_ne!(secret(&first), secret(&rotated));
    assert_eq!(secret(&rotated), secret(&after));
    assert!(plain.status.success(), "{plain:?}");
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(
        text(&refused.stderr).contains("has no webhook"),
        "{refused:?}"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automations_runs_show_the_state_the_daemon_resolved() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let made = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "Digest",
            "--prompt",
            "Say hello",
            "--auto",
            "--access",
            "full",
            "--terminal",
        ])
        .await;
    assert!(made.status.success(), "{made:?}");
    let empty = harness.concierge(&["automation", "runs", "Digest"]).await;
    let ran = harness.concierge(&["run", "Digest", "--follow"]).await;
    assert!(ran.status.success(), "{ran:?}");

    // The Run's outcome is recorded just after its turn ends.
    let mut runs = harness.concierge(&["automation", "runs", "Digest"]).await;
    for _ in 0..50 {
        if text(&runs.stdout).contains("Completed") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        runs = harness.concierge(&["automation", "runs", "Digest"]).await;
    }

    assert!(text(&empty.stdout).starts_with("No Runs yet."), "{empty:?}");
    assert!(text(&runs.stdout).contains("terminal"), "{runs:?}");
    assert!(text(&runs.stdout).contains("Completed"), "{runs:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn computer_use_stop_stops_a_tasks_session_for_its_turn() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let id = task.id.to_string();

    let stopped = harness.concierge(&["computer-use", "stop", &id]).await;

    assert!(stopped.status.success(), "{stopped:?}");
    assert_eq!(
        text(&stopped.stderr),
        format!(
            "Stopped Computer use for Task {} until its next turn.\n",
            &id[..13]
        )
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn daemon_restart_says_it_restarts_once_no_task_works_and_can_be_withdrawn() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let asked = harness.concierge(&["daemon", "restart"]).await;
    let withdrawn = harness.concierge(&["daemon", "restart", "--cancel"]).await;

    assert!(asked.status.success(), "{asked:?}");
    assert!(
        text(&asked.stderr).starts_with(&format!(
            "Restarting the daemon ({}); no Task is working.",
            env!("CARGO_PKG_VERSION")
        )),
        "{}",
        text(&asked.stderr)
    );
    assert!(withdrawn.status.success(), "{withdrawn:?}");
    assert_eq!(
        text(&withdrawn.stderr),
        "The daemon won't restart for now.\n"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_automation_reaches_its_folders_and_no_further_unless_told() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let made = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "Digest",
            "--prompt",
            "Say hello",
            "--terminal",
        ])
        .await;
    let client = harness.client().await;
    let listed = client.list_automations().await.unwrap();

    assert!(made.status.success(), "{made:?}");
    assert_eq!(listed[0].spec.access, AccessLevel::FolderAccess);
    harness.stop().await;
}

fn defaults(
    access: AccessLevel,
    approval_mode: ApprovalMode,
    grants: &[Grant],
    follow_last_choice: bool,
) -> NewTaskDefaults {
    NewTaskDefaults {
        access,
        approval_mode,
        grants: grants.to_vec(),
        follow_last_choice,
        model: None,
        thinking_level: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_shows_what_new_tasks_start_with() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let before = harness.concierge(&["defaults"]).await;
    harness
        .client()
        .await
        .set_new_task_defaults(defaults(
            AccessLevel::HomeAccess,
            ApprovalMode::Auto,
            &[Grant::BrowserControl],
            false,
        ))
        .await
        .unwrap();

    let after = harness.concierge(&["defaults"]).await;

    assert!(before.status.success(), "{before:?}");
    assert_eq!(
        text(&before.stdout),
        "Access level              Full access\n\
         Approval mode             Ask\n\
         Grants                    none\n\
         Model                     Claude Code's default\n\
         Thinking level            Claude Code's default\n\
         Follows your last choice  yes\n"
    );
    assert_eq!(
        text(&after.stdout),
        "Access level              Home access\n\
         Approval mode             Auto\n\
         Grants                    Browser control\n\
         Model                     Claude Code's default\n\
         Thinking level            Claude Code's default\n\
         Follows your last choice  no\n"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_changes_what_is_named_and_prints_what_was_stored() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let set = harness
        .concierge(&[
            "defaults",
            "set",
            "--access",
            "folder",
            "--auto",
            "--grant",
            "browser-control",
            "--follow-last",
            "off",
        ])
        .await;
    let kept = harness.concierge(&["defaults", "set", "--no-grants"]).await;

    assert!(set.status.success(), "{set:?}");
    assert_eq!(
        text(&set.stdout),
        "Access level              Folder access\n\
         Approval mode             Auto\n\
         Grants                    Browser control\n\
         Model                     Claude Code's default\n\
         Thinking level            Claude Code's default\n\
         Follows your last choice  no\n"
    );
    assert!(kept.status.success(), "{kept:?}");
    assert_eq!(
        text(&kept.stdout),
        "Access level              Folder access\n\
         Approval mode             Auto\n\
         Grants                    none\n\
         Model                     Claude Code's default\n\
         Thinking level            Claude Code's default\n\
         Follows your last choice  no\n"
    );
    assert_eq!(
        harness
            .client()
            .await
            .new_task_defaults()
            .await
            .unwrap()
            .defaults,
        defaults(AccessLevel::FolderAccess, ApprovalMode::Auto, &[], false)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_changes_the_model_and_thinking_level_and_default_clears_them() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let set = harness
        .concierge(&["defaults", "set", "--model", "opus", "--thinking", "xhigh"])
        .await;
    let stored = harness.client().await.new_task_defaults().await.unwrap();
    let cleared = harness
        .concierge(&[
            "defaults",
            "set",
            "--model",
            "default",
            "--thinking",
            "default",
        ])
        .await;

    assert!(set.status.success(), "{set:?}");
    assert!(
        text(&set.stdout).contains(
            "Model                     opus\n\
             Thinking level            Extra high\n"
        ),
        "{}",
        text(&set.stdout)
    );
    assert_eq!(stored.defaults.model.as_deref(), Some("opus"));
    assert_eq!(stored.defaults.thinking_level, Some(ThinkingLevel::Xhigh));
    assert!(cleared.status.success(), "{cleared:?}");
    assert!(
        text(&cleared.stdout).contains(
            "Model                     Claude Code's default\n\
             Thinking level            Claude Code's default\n"
        ),
        "{}",
        text(&cleared.stdout)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_refuses_a_model_name_that_could_be_a_flag() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness
        .concierge(&["defaults", "set", "--model=--bare"])
        .await;

    assert!(!output.status.success(), "{output:?}");
    assert!(
        text(&output.stderr).contains("isn't a model name"),
        "{}",
        text(&output.stderr)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_with_nothing_named_is_a_usage_error() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness.concierge(&["defaults", "set"]).await;

    assert!(!output.status.success(), "{output:?}");
    assert_eq!(text(&output.stdout), "");
    assert!(
        text(&output.stderr).contains("name what to change"),
        "{}",
        text(&output.stderr)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_set_refuses_a_grant_its_level_does_not_permit() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness
        .concierge(&[
            "defaults",
            "set",
            "--access",
            "home",
            "--grant",
            "computer-use",
        ])
        .await;

    assert!(!output.status.success(), "{output:?}");
    assert!(
        text(&output.stderr).contains("Computer use needs Full access"),
        "{}",
        text(&output.stderr)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn chat_starts_with_the_default_grants_unless_told_otherwise() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    client
        .set_new_task_defaults(defaults(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            &[Grant::BrowserControl],
            true,
        ))
        .await
        .unwrap();

    let by_default = harness.concierge(&["chat", "hello"]).await;
    let none = harness.concierge(&["chat", "--no-grants", "hello"]).await;
    let named = harness
        .concierge(&["chat", "--grant", "computer-use", "hello"])
        .await;
    let both = harness
        .concierge(&["chat", "--no-grants", "--grant", "computer-use", "hello"])
        .await;

    let new_task = |output: &Output| -> TaskId {
        text(&output.stderr)
            .lines()
            .find_map(|line| line.strip_prefix("Task "))
            .unwrap()
            .parse()
            .unwrap()
    };
    let tasks = client.list_tasks(true).await.unwrap();
    let grants_of = |task: TaskId| {
        tasks
            .iter()
            .find(|info| info.id == task)
            .unwrap()
            .grants
            .clone()
    };
    assert_eq!(grants_of(new_task(&by_default)), [Grant::BrowserControl]);
    assert_eq!(grants_of(new_task(&none)), Vec::<Grant>::new());
    assert_eq!(grants_of(new_task(&named)), [Grant::ComputerUse]);
    assert!(!both.status.success(), "{both:?}");
    assert!(text(&both.stderr).contains("cannot be used with"));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn diagnostics_prints_the_report_the_uis_copy() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness.concierge(&["diagnostics"]).await;

    assert!(output.status.success(), "{output:?}");
    let report = text(&output.stdout);
    let version = env!("CARGO_PKG_VERSION");
    assert!(
        report.starts_with(&format!(
            "Concierge diagnostics\n\nCLI\nVersion: {version}\n\nDaemon\nVersion: {version}\n"
        )),
        "{report}"
    );
    for line in [
        &format!("Socket: {}", harness.socket().display()),
        "Signed in: yes, with a Claude subscription",
        "Sandbox: available (/nowhere/bwrap)",
        "Browser control: available",
    ] {
        assert!(
            report.lines().any(|found| found == line),
            "{line}\n{report}"
        );
    }
    let titles: Vec<&str> = report
        .split("\n\n")
        .filter_map(|section| section.lines().next())
        .collect();
    assert_eq!(
        titles,
        [
            "Concierge diagnostics",
            "CLI",
            "Daemon",
            "Claude Code",
            "Environment",
            "This machine",
            "Storage"
        ]
    );
    assert_eq!(text(&output.stderr), "");
    harness.stop().await;
}

// The Connectors tests need a daemon that knows Connectors. Until it does,
// it answers "This daemon doesn't know Connectors yet." and they fail.

#[tokio::test(flavor = "multi_thread")]
async fn connectors_says_when_claude_code_has_loaded_no_mcp_server_yet() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let listed = harness.concierge(&["connectors"]).await;

    assert!(listed.status.success(), "{listed:?}");
    assert!(
        text(&listed.stdout).contains("Concierge lists the MCP servers Claude Code loads"),
        "{listed:?}"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn connectors_set_stores_a_setting_for_a_name_and_shows_it_back() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let task = harness
        .client()
        .await
        .create_task(ApprovalMode::Ask)
        .await
        .unwrap()
        .id
        .to_string();
    let set = harness
        .concierge(&[
            "connectors",
            "set",
            "plugin:hm:ledger",
            "off",
            "--task",
            &task,
        ])
        .await;
    let others = harness
        .concierge(&["connectors", "set", "--others", "ask"])
        .await;

    assert!(set.status.success(), "{set:?}");
    assert!(
        text(&set.stdout).contains("plugin:hm:ledger: Off"),
        "{set:?}"
    );
    assert!(
        text(&set.stderr).contains("hasn't seen a Connector by that name"),
        "{set:?}"
    );
    assert!(others.status.success(), "{others:?}");
    assert!(
        text(&others.stdout).contains("Connectors not named: Ask first"),
        "{others:?}"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn connectors_set_refuses_a_setting_it_doesnt_know() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let output = harness
        .concierge(&["connectors", "set", "plugin:hm:ledger", "sometimes"])
        .await;

    assert!(!output.status.success(), "{output:?}");
    assert!(
        text(&output.stderr).contains("isn't a setting; use allowed, ask, off or default"),
        "{}",
        text(&output.stderr)
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automation_made_with_connector_can_use_only_those() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));

    let made = harness
        .concierge(&[
            "automation",
            "create",
            "--name",
            "Triage",
            "--prompt",
            "Sort the mail",
            "--terminal",
            "--connector",
            "plugin:hm:ledger",
        ])
        .await;
    let shown = harness
        .concierge(&["connectors", "--automation", "triage"])
        .await;
    let freed = harness
        .concierge(&["automation", "edit", "triage", "--all-connectors"])
        .await;
    let shown_again = harness
        .concierge(&["connectors", "--automation", "triage"])
        .await;

    assert!(made.status.success(), "{made:?}");
    assert!(
        text(&made.stderr).contains("Its Runs can use only: plugin:hm:ledger."),
        "{made:?}"
    );
    let shown = text(&shown.stdout);
    assert!(shown.contains("plugin:hm:ledger: Allowed"), "{shown}");
    assert!(
        shown.contains("The Automation says about Connectors it doesn't name: Off"),
        "{shown}"
    );
    assert!(freed.status.success(), "{freed:?}");
    let shown_again = text(&shown_again.stdout);
    assert!(!shown_again.contains("plugin:hm:ledger"), "{shown_again}");
    harness.stop().await;
}
