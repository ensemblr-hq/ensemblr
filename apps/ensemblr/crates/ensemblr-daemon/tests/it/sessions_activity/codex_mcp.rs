//! Exercises the Codex MCP hook and the daemon's approval path together.

use crate::support::PATIENCE;
use std::fs;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

use ensemblr_core::followup::SendHow;
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::{ApprovalAnswer, PermissionMode, RefuseReason};
use ensemblr_core::timeline::EntryKind;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{NewSession, Request, Response};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt as _;

use super::{CODEX, entries, marked, world};

/// Opens a Codex turn under the supplied Workspace mode and Plan Mode setting.
async fn mcp_turn(
    daemon: &InProcess,
    workspace: WorkspaceId,
    plan: bool,
    mode: PermissionMode,
) -> SessionId {
    daemon
        .request(Request::SetPermissionMode {
            workspace,
            mode: Some(mode),
        })
        .await
        .unwrap();
    let response = daemon
        .request(Request::StartSession(NewSession {
            id: None,
            workspace,
            model: Some("codex/gpt-sol".to_owned()),
            thinking: None,
            prompt: Some(Message::text("mcp fixture")),
            prompt_id: None,
            modes: Some(SessionModes { plan, afk: false }),
            linked: Vec::new(),
            worktree: None,
        }))
        .await
        .unwrap();
    let Response::SessionStarted { summary } = response else {
        panic!("{response:?}")
    };
    summary.id
}

/// Runs the configured gate hook with the name the model-facing handler supplies.
async fn mcp_hook(bin: &Path, name: &str) -> Output {
    marked(&bin.join("mcp-turn")).await;
    let request: Value =
        serde_json::from_slice(&fs::read(bin.join("mcp-thread")).unwrap()).unwrap();
    let hook = &request["params"]["config"]["hooks"]["PreToolUse"][0];
    assert_eq!(hook["matcher"], "^(Bash|mcp__.*)$");
    let mut child = tokio::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(hook["hooks"][0]["command"].as_str().unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(
            json!({
                "session_id": "01a15d9e-0000-7000-8000-000000000001",
                "turn_id": "t2",
                "hook_event_name": "PreToolUse",
                "tool_name": name,
                "tool_use_id": "fixture-call",
                "tool_input": {"number": 42},
            })
            .to_string()
            .as_bytes(),
        )
        .await
        .unwrap();
    drop(stdin);
    tokio::time::timeout(PATIENCE, child.wait_with_output())
        .await
        .unwrap()
        .unwrap()
}

/// A Codex that takes `onFailure` is told to block a call whose hook can't
/// run, rather than run it.
#[tokio::test]
async fn a_codex_session_asks_codex_to_block_a_call_whose_hook_fails() {
    let script = CODEX.replace("codex-cli 0.166.0", "codex-cli 0.180.0");
    let (fixture, daemon, workspace) = world("codex", &script).await;
    let bin = fixture.temp.path().join("bin");

    mcp_turn(&daemon, workspace, false, PermissionMode::default()).await;

    marked(&bin.join("mcp-turn")).await;
    let request: Value =
        serde_json::from_slice(&fs::read(bin.join("mcp-thread")).unwrap()).unwrap();
    let handler = &request["params"]["config"]["hooks"]["PreToolUse"][0]["hooks"][0];
    assert_eq!(handler["onFailure"], "block", "{handler}");
}

#[tokio::test]
async fn codex_mcp_hook_records_one_refusal_in_plan_mode_and_read_only() {
    let look_alike = "mcp__ensemblr__ensemblr_evil__get_workspace";
    for (plan, mode, name, recorded) in [
        (
            true,
            PermissionMode::ApprovalRequired,
            "mcp__plugin__write",
            "mcp__plugin__write",
        ),
        (
            false,
            PermissionMode::ReadOnly,
            "mcp__codex_apps__github__get_issue",
            "mcp__codex_apps__github__get_issue",
        ),
        (
            true,
            PermissionMode::ApprovalRequired,
            look_alike,
            look_alike,
        ),
        (
            false,
            PermissionMode::ReadOnly,
            "mcp__plugin__get`\nissue",
            "mcp__plugin__getissue",
        ),
    ] {
        let (fixture, daemon, workspace) = world("codex", CODEX).await;
        let session = mcp_turn(&daemon, workspace, plan, mode).await;
        let output = mcp_hook(&fixture.temp.path().join("bin"), name).await;
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert_ne!(String::from_utf8_lossy(&output.stderr).trim(), "");
        let refused = tokio::time::timeout(PATIENCE, async {
            loop {
                let refused: Vec<_> = entries(&daemon, session)
                    .await
                    .into_iter()
                    .filter_map(|entry| match entry.kind {
                        EntryKind::ToolRefused { tool, reason, .. } => Some((tool, reason)),
                        EntryKind::ApprovalRequested { .. } => {
                            panic!("Codex should not have asked")
                        }
                        _ => None,
                    })
                    .collect();
                if !refused.is_empty() {
                    return refused;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(refused, [(recorded.to_owned(), RefuseReason::Unvouched)]);
        daemon.close();
    }
}

/// Supplies the tool start and elicitation that Codex sends for a prompt-mode call.
async fn mcp_approval(
    daemon: &InProcess,
    bin: &Path,
    session: SessionId,
    server: &str,
    tool: &str,
) {
    let started = json!({
        "method": "item/started",
        "params": {
            "threadId": "01a15d9e-0000-7000-8000-000000000001",
            "turnId": "t2",
            "item": {
                "id": "fixture-call", "type": "mcpToolCall", "server": server, "tool": tool,
                "status": "inProgress", "arguments": {"number": 42},
                "result": null, "error": null, "durationMs": null,
            }
        }
    });
    let event = json!({
        "id": "fixture-approval",
        "method": "mcpServer/elicitation/request",
        "params": {
            "threadId": "01a15d9e-0000-7000-8000-000000000001",
            "turnId": "t2",
            "serverName": server,
            "mode": "form",
            "message": format!("Allow this server to run tool \"{tool}\"?"),
            "requestedSchema": {"type": "object", "properties": {}},
            "_meta": {"codex_approval_kind": "mcp_tool_call", "tool_name": tool, "tool_params": {"number": 42}},
        }
    });
    fs::write(bin.join("mcp-approval"), format!("{started}\n{event}\n")).unwrap();
    daemon
        .request(Request::SendMessage {
            session,
            message: Message::text("fixture sends MCP approval"),
            how: SendHow::Steer,
            prompt_id: None,
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn codex_mcp_hook_pass_preserves_the_one_approval_path() {
    for (control, server, tool) in [
        (false, "plugin", "read"),
        (true, "ensemblr", "ensemblr_get_workspace"),
    ] {
        let (fixture, daemon, workspace) = world("codex", CODEX).await;
        let session = mcp_turn(
            &daemon,
            workspace,
            control,
            PermissionMode::ApprovalRequired,
        )
        .await;
        let bin = fixture.temp.path().join("bin");
        let output = mcp_hook(&bin, &format!("mcp__{server}__{tool}")).await;
        assert!(output.status.success(), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        mcp_approval(&daemon, &bin, session, server, tool).await;
        let answer_file = bin.join("mcp-answer");
        if !control {
            let request = tokio::time::timeout(PATIENCE, async {
                loop {
                    for entry in entries(&daemon, session).await {
                        if let EntryKind::ApprovalRequested { request, .. } = entry.kind {
                            return request;
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
            assert!(!answer_file.exists());
            daemon
                .request(Request::AnswerApproval {
                    session,
                    request,
                    answer: ApprovalAnswer::Allow,
                })
                .await
                .unwrap();
        }
        marked(&answer_file).await;
        let answer: Value = serde_json::from_slice(&fs::read(answer_file).unwrap()).unwrap();
        assert_eq!(answer["result"]["action"], "accept");
        let timeline = entries(&daemon, session).await;
        let approvals = timeline
            .iter()
            .filter(|entry| matches!(entry.kind, EntryKind::ApprovalRequested { .. }))
            .count();
        let calls = timeline
            .iter()
            .filter(|entry| matches!(entry.kind, EntryKind::ToolCall { .. }))
            .count();
        assert_eq!(approvals, usize::from(!control));
        assert_eq!(calls, 1);
        assert!(
            !timeline
                .iter()
                .any(|entry| matches!(entry.kind, EntryKind::ToolRefused { .. }))
        );
        daemon.close();
    }
}
