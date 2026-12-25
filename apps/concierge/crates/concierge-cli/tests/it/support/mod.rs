//! The daemon the `concierge` binary runs against in its tests, with the
//! fake `claude` from phase 2 (`crates/ensemblr-claude/tests/support/fake-claude`).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Output, Stdio};
use std::time::Duration;

use concierge_client::{Client, TaskEvent, TaskSubscription, Update};
use concierge_core::{ApprovalMode, TaskId};
use concierge_daemon::{Config, Daemon};
use ensemblr_claude::Cli;
use ensemblr_sandbox::Sandbox;
use tempfile::TempDir;
use tokio::process::Command;
use tokio::time::timeout;

pub(crate) const FAKE_CLAUDE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/ensemblr-claude/tests/support/fake-claude"
);

/// Long enough for a slow machine, short enough that a hang fails the test.
pub(crate) const PATIENCE: Duration = Duration::from_secs(20);

/// Every session starts with the `initialize` handshake.
pub(crate) const HANDSHAKE: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
"#;

/// Reads the user's message, then streams "Hello" in two pieces and ends
/// the turn.
pub(crate) const REPLY: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"message_start","message":{"id":"m1","content":[]}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"lo"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Hello"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#;

/// Reads the user's message and starts answering, then never finishes.
pub(crate) const STALLS: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"message_start","message":{"id":"m1","content":[]}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Thinking"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

/// A daemon on a temporary socket whose `claude` plays one scenario.
pub(crate) struct Harness {
    pub(crate) directory: TempDir,
    daemon: Option<Daemon>,
}

impl Harness {
    pub(crate) fn start(scenario: &str) -> Self {
        Self::serving(scenario, None)
    }

    /// A daemon whose `claude` plays `scenario` and answers `mcp_status`
    /// with `mcp_status`, a JSON object on one line without single quotes.
    pub(crate) fn reporting(scenario: &str, mcp_status: &str) -> Self {
        Self::serving(scenario, Some(mcp_status))
    }

    fn serving(scenario: &str, mcp_status: Option<&str>) -> Self {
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
        if let Some(status) = mcp_status {
            writeln!(
                wrapper,
                "FAKE_CLAUDE_MCP_STATUS='{status}'; export FAKE_CLAUDE_MCP_STATUS"
            )
            .unwrap();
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

    pub(crate) fn socket(&self) -> PathBuf {
        self.directory
            .path()
            .join("run")
            .join("concierge")
            .join("daemon.sock")
    }

    pub(crate) async fn client(&self) -> Client {
        Client::connect(self.socket(), "concierge-cli tests")
            .await
            .unwrap()
    }

    /// Runs `concierge` with `arguments` against this daemon, stdin closed.
    pub(crate) async fn concierge(&self, arguments: &[&str]) -> Output {
        self.concierge_with(&[], arguments).await
    }

    /// Runs `concierge` with `arguments` and the environment variables in
    /// `environment` against this daemon, stdin closed.
    pub(crate) async fn concierge_with(
        &self,
        environment: &[(&str, &str)],
        arguments: &[&str],
    ) -> Output {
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
    pub(crate) fn user_messages_sent(&self) -> usize {
        fs::read_to_string(self.directory.path().join("stdin"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.contains(r#""type":"user""#))
            .count()
    }

    pub(crate) async fn stop(mut self) {
        let daemon = self.daemon.take().unwrap();
        timeout(PATIENCE, daemon.shutdown()).await.unwrap();
    }
}

/// Starts a Task, sends it `text`, and waits for `stop` to pick out an
/// update.
pub(crate) async fn task_with_message(
    client: &Client,
    text: &str,
    stop: impl Fn(&Update) -> bool,
) -> (TaskId, TaskSubscription) {
    task_with_attachments(client, text, Vec::new(), stop).await
}

/// [`task_with_message`] with `attachments` on the message.
pub(crate) async fn task_with_attachments(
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

pub(crate) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
