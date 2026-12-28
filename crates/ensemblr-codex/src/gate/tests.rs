use std::os::unix::fs::OpenOptionsExt;
use std::process::Stdio;
use std::time::Duration;

use ensemblr_harness::{Event, PermissionDecision, PermissionRequestId};
use serde_json::json;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};
use tokio::time::timeout;

use super::{HOOK_KEY, MAX_REQUEST, REQUEST, Relay, is_trusted, read_request, trust_hash};

const WAIT: Duration = Duration::from_secs(10);

/// Runs the hook as Codex does: its command line through a login shell's
/// `-c`, the hook's input on stdin.
async fn run_hook(relay: &Relay, input: &serde_json::Value) -> Child {
    run_command(&relay.command(), input).await
}

async fn run_command(command: &str, input: &serde_json::Value) -> Child {
    let mut child = Command::new("/bin/sh")
        .arg("-c")
        .arg(command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.to_string().as_bytes()).await.unwrap();
    drop(stdin);
    child
}

fn bash_call(command: &str) -> serde_json::Value {
    json!({
        "session_id": "thr_1",
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_use_id": "call_7",
        "tool_input": {"command": command},
    })
}

async fn next_request(relay: &mut Relay) -> ensemblr_harness::PermissionRequest {
    match timeout(WAIT, relay.next_event()).await.unwrap() {
        Event::ToolGate(request) => request,
        other => panic!("not a gate call: {other:?}"),
    }
}

#[tokio::test]
async fn a_hook_call_arrives_as_a_tool_gate_and_an_allow_lets_it_run() {
    let mut relay = Relay::open().unwrap();
    let hook = run_hook(&relay, &bash_call("git push --force")).await;
    let request = next_request(&mut relay).await;
    assert_eq!(request.tool_name, "Bash");
    assert_eq!(request.input, json!({"command": "git push --force"}));
    assert_eq!(request.tool_use_id.as_deref(), Some("call_7"));
    assert!(relay.answer(&request.id, &PermissionDecision::allow()));
    let output = timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty(), "{output:?}");
}

/// Builds a Codex pre-tool hook payload for the MCP tool `name`.
fn mcp_call(name: &str) -> serde_json::Value {
    json!({
        "session_id": "thr_1",
        "turn_id": "t2",
        "hook_event_name": "PreToolUse",
        "tool_name": name,
        "tool_use_id": "call_7",
        "tool_input": {"number": 42},
    })
}

#[tokio::test]
async fn an_mcp_hook_passes_the_name_only_for_display() {
    let mut relay = Relay::open().unwrap();
    for name in [
        "mcp__codex_apps__github__get_issue",
        "mcp__short_a6b5c4d3e2f1",
        "mcp__unknown",
    ] {
        let hook = run_hook(&relay, &mcp_call(name)).await;
        let request = next_request(&mut relay).await;
        assert_eq!(request.tool_name, "Codex MCP tool");
        assert_eq!(request.display_name.as_deref(), Some(name));
        assert_eq!(request.tool_use_id.as_deref(), Some("call_7"));
        assert!(relay.answer(&request.id, &PermissionDecision::deny("Unvouched")));
        let output = timeout(WAIT, hook.wait_with_output())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        assert_eq!(String::from_utf8_lossy(&output.stderr).trim(), "Unvouched");
    }
}

#[tokio::test]
async fn a_possible_control_server_call_leaves_no_gate_request() {
    let mut relay = Relay::open().unwrap();
    for name in [
        "mcp__ensemblr__ensemblr_get_workspace",
        "mcp__ensemblr_a6b5c4d3e2f1__ensemblr_get_workspace",
    ] {
        let hook = run_hook(&relay, &mcp_call(name)).await;
        let output = tokio::select! {
            output = timeout(WAIT, hook.wait_with_output()) => output.unwrap().unwrap(),
            event = relay.next_event() => panic!("the hook should defer this name: {event:?}"),
        };
        assert!(output.status.success(), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
    }
}

#[tokio::test]
async fn a_server_or_tool_that_only_starts_like_the_control_server_reaches_the_gate() {
    let mut relay = Relay::open().unwrap();
    for name in [
        "mcp__ensemblr__evil__write",
        "mcp__ensemblr__ensemblr_evil__write",
        "mcp__ensemblr__write",
        "mcp__ensemblr_a6b5c4d3e2f1__write",
        "mcp__ensemblr_a6b5c4d3e2f1__ensemblr_evil__write",
    ] {
        let hook = run_hook(&relay, &mcp_call(name)).await;
        let request = next_request(&mut relay).await;
        assert_eq!(request.tool_name, "Codex MCP tool", "{name}");
        assert!(relay.answer(&request.id, &PermissionDecision::deny("No.")));
        let output = timeout(WAIT, hook.wait_with_output())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{name}: {output:?}");
    }
}

/// Runs the hook as `command` for `input`, denies its call with `message`,
/// and returns how the hook ended.
async fn denied(relay: &mut Relay, command: &str, message: &str) -> std::process::Output {
    let hook = run_command(command, &bash_call("touch x")).await;
    let request = next_request(relay).await;
    assert!(relay.answer(&request.id, &PermissionDecision::deny(message)));
    timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn a_denied_hook_call_is_blocked_with_the_message() {
    let mut relay = Relay::open().unwrap();
    let command = relay.command();
    let output = denied(&mut relay, &command, "Read only: it's a 'write'.\nNo.").await;
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim(),
        "Read only: it's a 'write'.\nNo."
    );
}

#[tokio::test]
async fn a_shell_profile_that_prints_cannot_turn_a_deny_into_an_allow() {
    let mut relay = Relay::open().unwrap();
    let command = format!("echo Welcome; {}", relay.command());
    let output = denied(&mut relay, &command, "No.").await;
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stderr).trim(), "No.");
}

#[tokio::test]
async fn a_deny_without_a_reason_still_blocks_with_one() {
    let mut relay = Relay::open().unwrap();
    let command = relay.command();
    let output = denied(&mut relay, &command, " ").await;
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_ne!(String::from_utf8_lossy(&output.stderr).trim(), "");
}

#[tokio::test]
async fn an_allow_without_the_calls_token_blocks_it() {
    let mut relay = Relay::open().unwrap();
    let hook = run_hook(&relay, &bash_call("git push --force")).await;
    let request = next_request(&mut relay).await;
    // Another process of the same user writes to the call's FIFO first.
    let fifo = relay.open[&request.id].directory.join("a");
    tokio::task::spawn_blocking(move || std::fs::write(fifo, "allow\n"))
        .await
        .unwrap()
        .unwrap();
    let output = timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[tokio::test]
async fn a_hook_call_nobody_answers_is_blocked_at_its_deadline() {
    let mut relay = Relay::open().unwrap();
    let command = relay.command_with(Duration::from_secs(1));
    let hook = run_command(&command, &bash_call("touch x")).await;
    let _unanswered = next_request(&mut relay).await;
    let output = timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[tokio::test]
async fn a_hook_call_whose_answer_fifo_is_removed_is_still_blocked_at_its_deadline() {
    let mut relay = Relay::open().unwrap();
    let command = relay.command_with(Duration::from_secs(1));
    let hook = run_command(&command, &bash_call("touch x")).await;
    let _unanswered = next_request(&mut relay).await;
    let fifo = relay
        .open
        .values()
        .next()
        .unwrap()
        .directory
        .join(super::ANSWER);
    // A writer's nonblocking open succeeds only once the script's `cat`
    // has the FIFO open, and held, it leaves that `cat` blocked in its read.
    let writer = timeout(WAIT, async {
        loop {
            let opened = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(nix::fcntl::OFlag::O_NONBLOCK.bits())
                .open(&fifo);
            match opened {
                Ok(writer) => break writer,
                Err(_) => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
    })
    .await
    .unwrap();
    std::fs::remove_file(&fifo).unwrap();

    let output = timeout(WAIT, hook.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    drop(writer);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[tokio::test]
async fn a_hook_call_with_no_session_to_judge_it_is_blocked() {
    let relay = Relay::open().unwrap();
    let command = relay.command();
    drop(relay);
    let output = timeout(
        WAIT,
        Command::new("/bin/sh")
            .arg("-c")
            .arg(command)
            .stdin(Stdio::null())
            .output(),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("Ensemblr could not judge this call.")
    );
}

#[tokio::test]
async fn an_unreadable_hook_call_is_refused_without_reaching_the_caller() {
    let mut relay = Relay::open().unwrap();
    let mut child = Command::new("/bin/sh")
        .arg("-c")
        .arg(relay.command())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(b"not json").await.unwrap();
    drop(stdin);
    let output = timeout(WAIT, child.wait_with_output())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim(),
        "Ensemblr couldn't read this call."
    );
    assert!(
        timeout(Duration::from_millis(200), relay.next_event())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_hook_input_over_the_limit_is_refused() {
    let call = tempfile::tempdir().unwrap();
    let size = usize::try_from(MAX_REQUEST).unwrap() + 1;
    std::fs::write(call.path().join(REQUEST), vec![b' '; size]).unwrap();
    let error = read_request(call.path()).await.unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
}

#[tokio::test]
async fn only_the_hooks_own_calls_are_answered_by_it() {
    let mut relay = Relay::open().unwrap();
    let theirs = PermissionRequestId::new("7".to_owned());
    assert!(!relay.answer(&theirs, &PermissionDecision::allow()));
}

#[tokio::test]
async fn the_hook_is_enabled_and_trusted_under_codexs_own_hash() {
    let relay = Relay::open().unwrap();
    let config = relay.thread_config();
    let handler = &config["PreToolUse"][0]["hooks"][0];
    assert_eq!(handler["timeout"], 86_400);
    assert_eq!(
        config["state"][HOOK_KEY],
        json!({"enabled": true, "trusted_hash": trust_hash(handler)})
    );
    // Codex 0.167's hash of this definition, as its `hooks.state` records it.
    let known =
        json!({"async": false, "command": "/usr/bin/true", "timeout": 86_400, "type": "command"});
    assert_eq!(
        trust_hash(&known),
        "sha256:0cb2993aa36464651cdc2132ed98c4f32a8afb50313a0a008f55c9fb2bf00305"
    );
}

#[test]
fn only_an_enabled_trusted_hook_under_its_key_counts() {
    let listed = |key: &str, enabled: bool, trust: &str, matcher: &str| {
        json!({"data": [{"cwd": "/w", "hooks": [
            {"key": key, "enabled": enabled, "trustStatus": trust, "matcher": matcher},
        ]}]})
    };
    let matcher = "^(Bash|mcp__.*)$";
    assert!(!is_trusted(&listed(HOOK_KEY, true, "trusted", "Bash")));
    assert!(is_trusted(&listed(HOOK_KEY, true, "trusted", matcher)));
    assert!(!is_trusted(&listed(HOOK_KEY, true, "untrusted", matcher)));
    assert!(!is_trusted(&listed(HOOK_KEY, false, "trusted", matcher)));
    assert!(!is_trusted(&listed(
        "/u/.codex/hooks.json:pre_tool_use:0:0",
        true,
        "trusted",
        matcher
    )));
    assert!(!is_trusted(&json!({"data": []})));
}
