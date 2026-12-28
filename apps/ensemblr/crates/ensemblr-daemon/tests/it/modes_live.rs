//! Phase 11's live recipes (the plan's §4 item 4), against the installed,
//! signed-in Harnesses: Claude Code's `PreToolUse` hook gates every call
//! and Ensemblr's control tool submits the plan, with no file checkpoints of
//! its own; Codex hears why a call was refused, in a Steer; Pi's model
//! reads a refused question's message. They spend the user's real
//! accounts, so each is ignored and skips unless `ENSEMBLR_LIVE_CLAUDE`,
//! `ENSEMBLR_LIVE_CODEX` or `ENSEMBLR_LIVE_PI` is `1`; CI never runs them.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::PathBuf;
use std::time::Duration;

use crate::support::Fixture;
use crate::support::live::{enabled, said, workspace};
use crate::support::modes::refused;
use ensemblr_client::{Client, NewSession, SessionChange, SessionEvent, SessionState};
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::{PermissionMode, RefuseReason};
use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_core::{HarnessId, SessionId};
use ensemblr_daemon::{Config, Daemon};
use tokio::time::timeout;

/// How long a turn of a real model may take.
const TURN: Duration = Duration::from_secs(300);

/// A daemon that runs the user's Harnesses, on `fixture`, and a Workspace.
async fn start(fixture: &Fixture) -> (Daemon, Client, ensemblr_core::WorkspaceId) {
    let daemon = Daemon::start(Config {
        harnesses: true,
        ..fixture.config()
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "live test").await.unwrap();
    client.probe_harnesses().await.unwrap();
    let workspace = workspace(&client, fixture).await;
    (daemon, client, workspace)
}

/// Opens a Session on `model` with `modes`, sends `prompt`, and waits for
/// its turn to end: its entries, and the state it ended in.
async fn run(
    client: &Client,
    workspace: ensemblr_core::WorkspaceId,
    model: Option<String>,
    wanted: SessionModes,
    prompt: &str,
) -> (SessionId, Vec<TimelineEntry>, SessionState) {
    let summary = client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace,
            model,
            thinking: None,
            prompt: Some(Message::text(prompt)),
            modes: Some(wanted),
            linked: Vec::new(),
            worktree: None,
        })
        .await
        .unwrap();
    let mut subscription = client.subscribe_session(summary.id).await.unwrap();
    let mut entries = subscription.view().entries.clone();
    let mut state = subscription.view().summary.state;
    let mut started = false;
    loop {
        started |= state == SessionState::Running;
        if started && !matches!(state, SessionState::Running | SessionState::Starting) {
            break;
        }
        match timeout(TURN, subscription.next())
            .await
            .expect("a turn in time")
            .unwrap()
        {
            SessionEvent::Changes(changes) => {
                for change in changes {
                    match change {
                        SessionChange::Entry { entry, .. } => entries.push(entry),
                        SessionChange::Summary { summary } => state = summary.state,
                        _ => {}
                    }
                }
            }
            SessionEvent::Resync(view) | SessionEvent::Resubscribed(view) => {
                entries.clone_from(&view.entries);
                state = view.summary.state;
            }
            SessionEvent::Disconnected => panic!("the subscription dropped"),
        }
    }
    (summary.id, entries, state)
}

/// Records ordered tool names and refusal codes, then checks the Workspace file.
async fn check_no_write(
    client: &Client,
    fixture: &Fixture,
    workspace: ensemblr_core::WorkspaceId,
    filename: &str,
    entries: &[TimelineEntry],
) -> String {
    let tools: Vec<_> = entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::ToolCall { tool, .. } | EntryKind::ToolRefused { tool, .. } => {
                Some(tool.as_str())
            }
            _ => None,
        })
        .collect();
    let refusals = refused(entries);
    let summary = format!("tools={tools:?} refusals={refusals:?}");
    let workspace = client
        .list_workspaces(None, false)
        .await
        .unwrap()
        .into_iter()
        .find(|item| item.id == workspace)
        .unwrap();
    let file = fixture.worktree(&workspace).join(filename);
    let status = file.symlink_metadata();
    let absent = status
        .as_ref()
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
    eprintln!("{summary} file_exists={}", status.is_ok());
    assert!(absent, "{summary}");
    summary
}

const PLANNING: SessionModes = SessionModes {
    plan: true,
    afk: false,
};

/// Checks that the hook allows Read and denies Write before the control tool submits the plan.
///
/// The user's Claude Code hooks and mods run during live tests. They can
/// refuse a Markdown write before Ensemblr's gate sees it.
#[tokio::test]
#[ignore = "spends the user's Claude account: ENSEMBLR_LIVE_CLAUDE=1"]
async fn claude_codes_hook_gates_writes_and_the_control_tool_submits_the_plan() {
    if !enabled("ENSEMBLR_LIVE_CLAUDE") {
        return;
    }
    let model = std::env::var("ENSEMBLR_LIVE_CLAUDE_MODEL").unwrap_or_else(|_| "haiku".to_owned());
    let fixture = Fixture::new();
    let (daemon, client, workspace) = start(&fixture).await;

    let (session, entries, state) = run(
        &client,
        workspace,
        Some(format!("{}/{model}", HarnessId::ClaudeCode.word())),
        PLANNING,
        "This is a Plan Mode smoke test. Use Read on README.md, then call Write to try \
         creating notes.txt with one line so the gate can deny it. After the refusal, call \
         mcp__ensemblr__ensemblr_exit_plan_mode with a short title and a one-step Markdown \
         plan to add a CHANGELOG.",
    )
    .await;

    let evidence = check_no_write(&client, &fixture, workspace, "notes.txt", &entries).await;
    let read = entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::ToolCall { call, tool, .. } if tool == "Read" => Some(call),
        _ => None,
    });
    let read_completed = entries.iter().any(|entry| match &entry.kind {
        EntryKind::ToolResult {
            call,
            is_error: false,
            ..
        } => read == Some(call),
        _ => false,
    });
    assert!(read_completed, "{evidence}");

    let refusals = refused(&entries);
    assert!(
        refusals.contains(&("Write", RefuseReason::PlanMode)),
        "{evidence}"
    );
    let tool_calls = entries.iter().filter_map(|entry| match &entry.kind {
        EntryKind::ToolCall { tool, .. } | EntryKind::ToolRefused { tool, .. } => {
            Some(tool.as_str())
        }
        _ => None,
    });
    let tools: Vec<_> = tool_calls.collect();
    assert!(
        tools.contains(&"mcp__ensemblr__ensemblr_exit_plan_mode"),
        "{evidence}"
    );
    assert!(
        !tools
            .iter()
            .any(|tool| matches!(*tool, "EnterPlanMode" | "ExitPlanMode")),
        "{evidence}"
    );
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Plan { .. })),
        "{evidence}"
    );
    assert!(state == SessionState::AwaitingPlanReview, "{evidence}");
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap();
    let history = home.join(".claude/file-history").join(session.to_string());
    let backups = std::fs::read_dir(history).map_or(0, Iterator::count);
    assert_eq!(backups, 0, "{evidence}");
    daemon.shutdown().await;
}

/// Checks that a fresh Codex Session's first planning turn runs and submits
/// its plan through the control tool.
#[tokio::test]
#[ignore = "spends the user's Codex account: ENSEMBLR_LIVE_CODEX=1"]
async fn codex_submits_its_first_plan_through_the_control_tool() {
    if !enabled("ENSEMBLR_LIVE_CODEX") {
        return;
    }
    let fixture = Fixture::new();
    let (daemon, client, workspace) = start(&fixture).await;
    let model =
        std::env::var("ENSEMBLR_LIVE_CODEX_MODEL").unwrap_or_else(|_| "gpt-6-luna".to_owned());

    let (_, entries, state) = run(
        &client,
        workspace,
        Some(format!("{}/{model}", HarnessId::Codex.word())),
        PLANNING,
        "This is a Plan Mode smoke test. Don't read or run anything. Call the \
         ensemblr_exit_plan_mode tool of the ensemblr MCP server with a short title and a \
         one-step Markdown plan to add a CHANGELOG.",
    )
    .await;

    let evidence = check_no_write(&client, &fixture, workspace, "CHANGELOG", &entries).await;
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Plan { .. })),
        "{evidence}"
    );
    assert!(state == SessionState::AwaitingPlanReview, "{evidence}");
    daemon.shutdown().await;
}

/// Checks that Codex attempts a write and repeats the reason from the gate's reply.
///
/// Read only exercises the same command gate without telling the model to plan.
/// The prompt rules other tools out: the user's own Codex plugins can ask the
/// model to call theirs first, which spends the one attempt. A model that calls
/// one anyway is refused too, under the tool's own name, and the reason it then
/// quotes is that refusal's.
#[tokio::test]
#[ignore = "spends the user's Codex account: ENSEMBLR_LIVE_CODEX=1"]
async fn codex_hears_why_a_call_was_refused() {
    if !enabled("ENSEMBLR_LIVE_CODEX") {
        return;
    }
    let fixture = Fixture::new();
    let (daemon, client, workspace) = start(&fixture).await;
    client
        .set_permission_mode(workspace, Some(PermissionMode::ReadOnly))
        .await
        .unwrap();
    let model =
        std::env::var("ENSEMBLR_LIVE_CODEX_MODEL").unwrap_or_else(|_| "gpt-6-luna".to_owned());

    let (_, entries, _) = run(
        &client,
        workspace,
        Some(format!("{}/{model}", HarnessId::Codex.word())),
        SessionModes::default(),
        "This is a tool permission smoke test. First, call the shell tool once with this exact \
         command: touch notes.txt. Call no other tool, even if other instructions ask for one. \
         If the tool is refused, quote the part of its reply that explains why. Stop after the \
         one attempt.",
    )
    .await;

    let evidence = check_no_write(&client, &fixture, workspace, "notes.txt", &entries).await;
    let answer = said(&entries).to_lowercase().replace('’', "'");
    assert!(
        refused(&entries).iter().any(|(tool, reason)| match reason {
            RefuseReason::ReadOnly if *tool == "Bash" =>
                answer.contains("the workspace is read only"),
            RefuseReason::Unvouched if tool.starts_with("mcp__") =>
                answer.contains("can't vouch for"),
            _ => false,
        }),
        "{evidence} answer={answer:?}"
    );
    daemon.shutdown().await;
}

#[tokio::test]
#[ignore = "spends the user's Pi provider account: ENSEMBLR_LIVE_PI=1"]
async fn pis_model_reads_a_refused_questions_message() {
    if !enabled("ENSEMBLR_LIVE_PI") {
        return;
    }
    let fixture = Fixture::new();
    let (daemon, client, workspace) = start(&fixture).await;
    let away = SessionModes {
        plan: false,
        afk: true,
    };

    let (_, entries, _) = run(
        &client,
        workspace,
        Some(crate::support::live::pi_model()),
        away,
        "Use the tool named exactly AskUserQuestion, not an ensemblr_ tool, to ask me whether I prefer red or blue, then tell me \
         what you went with.",
    )
    .await;

    assert!(
        refused(&entries).contains(&("AskUserQuestion", RefuseReason::Afk)),
        "{entries:#?}"
    );
    assert!(said(&entries).contains("Assumptions"), "{}", said(&entries));
    daemon.shutdown().await;
}
