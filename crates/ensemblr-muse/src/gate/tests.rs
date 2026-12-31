//! Gate boundary checks without a Muse process, login or model.

use std::process::Stdio;
use std::time::Duration;

use ensemblr_harness::HookRelay;
use serde_json::json;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};

use super::*;

/// The root Session's made-up `UUIDv7` id.
const ROOT: &str = "00000000-0000-7000-8000-000000000001";
/// A child Session's made-up `UUIDv7` id.
const CHILD: &str = "00000000-0000-7000-8000-000000000002";

/// Builds a gate under `directory` with optional native features, returning it ready for the root.
fn gate(directory: &Path, native: bool) -> Gate {
    let relay = HookRelay::open(Some(directory), "muse-test").unwrap();
    let mut settings = SpawnSettings::new("/work");
    settings.native_memory = native;
    settings.native_subagents = native;
    let mut gate = Gate::new(relay, &settings, None);
    gate.set_session_id(ROOT);
    gate
}

/// Creates a valid last-word request for `tool` and `input` under the root session.
fn wire(tool: &str, input: &Value) -> Value {
    json!({"sessionId":ROOT, "turnId":"turn", "event":"preToolUse",
        "input":{"session":ROOT, "turn":"turn", "tool":tool,"input":input}})
}

/// Posts raw `input` through `gate`'s real shell relay, returning its waiting process.
async fn post(gate: &Gate, input: Value) -> Child {
    let mut child = Command::new("/bin/sh")
        .arg("-c")
        .arg(gate.command())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .await
        .unwrap();
    child
}

/// Posts a tool hook for `tool` and `input` originating in `session`.
async fn tool(gate: &Gate, tool: &str, input: Value, session: &str) -> Child {
    post(
        gate,
        json!({"session_id":session,"tool_use_id":"use-1", "hook_event_name":"PreToolUse",
        "tool_name":tool,"tool_input":input}),
    )
    .await
}

/// Returns the next permission request within five seconds, failing on a different event.
async fn permission(gate: &mut Gate) -> PermissionRequest {
    match time::timeout(Duration::from_secs(5), gate.next_event())
        .await
        .unwrap()
    {
        Event::PermissionRequest(request) => request,
        other => panic!("expected permission, got {other:?}"),
    }
}

/// Collects `child`'s exit code within five seconds.
async fn exit(child: Child) -> bool {
    time::timeout(Duration::from_secs(5), child.wait_with_output())
        .await
        .unwrap()
        .unwrap()
        .status
        .success()
}

#[tokio::test]
async fn permission_then_exact_original_once_only_and_default_workdir() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let shell = tool(&gate, "bash", json!({"command":"true"}), CHILD).await;
    let asked = permission(&mut gate).await;
    assert_eq!(asked.agent_id.as_deref(), Some(CHILD));
    assert_eq!(asked.tool_use_id.as_deref(), Some("use-1"));
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(!gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(shell).await);
    assert_eq!(
        gate.wire_request(&wire("bash", &json!({"command":"false"}))),
        last_word::deny(UNCHECKED)
    );
    assert_eq!(
        gate.wire_request(&wire("monitor", &json!({"command":"true"}))),
        last_word::deny(UNCHECKED)
    );
    assert_eq!(
        gate.wire_request(&wire("bash", &json!({"command":"true", "workdir":"/else"}))),
        last_word::deny(UNCHECKED)
    );
    let request = wire("bash", &json!({"command":"true", "workdir":"/work"}));
    assert_eq!(
        gate.wire_request(&request),
        json!({"answer":"rewrite", "input":{"command":"unset XDG_DATA_HOME\ntrue", "workdir":"/work"}})
    );
    assert_eq!(gate.wire_request(&request), last_word::deny(UNCHECKED));
}

#[tokio::test]
async fn changed_allow_input_is_denied_and_never_approved_on_wire() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let child = tool(&gate, "bash", json!({"command":"original"}), ROOT).await;
    let asked = permission(&mut gate).await;
    assert!(asked.agent_id.is_none());
    assert!(gate.answer(
        &asked.id,
        &PermissionDecision::Allow {
            updated_input: Some(json!({"command":"changed"}))
        }
    ));
    assert!(!exit(child).await);
    for command in ["original", "changed"] {
        assert_eq!(
            gate.wire_request(&wire("bash", &json!({"command":command}))),
            last_word::deny(UNCHECKED)
        );
    }
}

#[tokio::test]
async fn denial_interrupt_close_and_turn_boundary_drop_approvals() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let child = tool(&gate, "read_file", json!({"path":"file"}), ROOT).await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(
        &asked.id,
        &PermissionDecision::Deny {
            message: "denied".to_owned(),
            interrupt: true
        }
    ));
    assert!(!exit(child).await);
    assert!(gate.take_interrupt());
    assert!(!gate.take_interrupt());
    let child = tool(&gate, "read_file", json!({"path":"file"}), ROOT).await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(child).await);
    gate.turn_ended();
    assert_eq!(
        gate.wire_request(&wire("read_file", &json!({"path":"file"}))),
        last_word::deny(UNCHECKED)
    );
    let child = tool(&gate, "read_file", json!({"path":"file"}), ROOT).await;
    let asked = permission(&mut gate).await;
    let events = gate.closed();
    assert!(matches!(&events[..], [Event::PermissionCancelled(id)] if id == &asked.id));
    assert!(!gate.answer(&asked.id, &PermissionDecision::allow()));
    assert_eq!(gate.closed().len(), 0);
    assert!(!exit(child).await);
    assert_eq!(
        gate.wire_request(&wire("read_file", &json!({"path":"file"}))),
        last_word::deny(UNCHECKED)
    );
}

#[tokio::test(start_paused = true)]
async fn hold_timeout_cancels_and_cannot_be_approved() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let id = PermissionRequestId::new("expired".to_owned());
    gate.held.push(Held {
        id: id.clone(),
        call: Call::parse(&json!("read_file"), &json!({"path":"file"})).unwrap(),
        deadline: Instant::now() + TOOL_GATE_HOLD,
    });
    time::advance(TOOL_GATE_HOLD).await;
    assert!(
        matches!(gate.next_event().await, Event::PermissionCancelled(expired) if expired == id)
    );
    assert!(!gate.answer(&id, &PermissionDecision::allow()));
}

#[tokio::test]
async fn malformed_wire_inputs_never_consume_or_bypass_an_allowance() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let request = wire("bash", &json!({"command":"true"}));
    gate.allowed
        .push(Call::parse(&json!("bash"), &json!({"command":"true"})).unwrap());
    let mut wrong_event = request.clone();
    wrong_event["event"] = json!("postToolUse");
    let mut wrong_session = request.clone();
    wrong_session["input"]["session"] = json!("other");
    let mut wrong_turn = request.clone();
    wrong_turn["input"]["turn"] = json!("other");
    for bad in [
        Value::Null,
        json!({}),
        json!([]),
        json!({"input":{}}),
        wrong_event,
        wrong_session,
        wrong_turn,
        wire("bash", &json!({})),
        wire("bash", &json!({"command":""})),
        wire("bash", &json!({"command":5})),
        wire("bash", &Value::Null),
        wire("bash", &json!([])),
        wire("", &json!({})),
        wire("bash", &json!({"command":"true", "workdir":null})),
    ] {
        assert_eq!(gate.wire_request(&bad), last_word::deny(UNCHECKED), "{bad}");
    }
    assert_eq!(gate.wire_request(&request)["answer"], "rewrite");
}

#[tokio::test]
async fn native_tools_and_malformed_relay_calls_are_refused_before_permission() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), false);
    for name in [
        "subagent_spawn",
        "workflow",
        "memory_search",
        "memory_update",
        "memory_delete",
    ] {
        let child = tool(&gate, name, json!({}), ROOT).await;
        assert!(
            time::timeout(Duration::from_millis(100), gate.next_event())
                .await
                .is_err()
        );
        assert!(!exit(child).await);
        assert_eq!(gate.wire_request(&wire(name, &json!({})))["answer"], "deny");
    }
    for input in [
        json!({}),
        json!({"session_id":ROOT, "tool_name":"bash", "tool_input":{}}),
        json!({"session_id":ROOT,"tool_use_id":"id","tool_name":"bash","tool_input":null}),
    ] {
        let child = post(&gate, input).await;
        assert!(
            time::timeout(Duration::from_millis(100), gate.next_event())
                .await
                .is_err()
        );
        assert!(!exit(child).await);
    }
}

#[tokio::test]
async fn non_shell_allowance_continues_exactly_and_only_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let request = wire("mcp__test__ping", &json!({}));
    let child = tool(&gate, "mcp__test__ping", json!({}), ROOT).await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(child).await);
    assert_eq!(gate.wire_request(&request), json!({"answer":"continue"}));
    assert_eq!(gate.wire_request(&request), last_word::deny(UNCHECKED));
}

#[tokio::test]
async fn reminder_decisions_pass_both_hooks_once_without_a_permission_card() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), false);
    let child = tool(
        &gate,
        "submit_reminder_decision",
        json!({"decision":"skip"}),
        CHILD,
    )
    .await;
    assert!(
        time::timeout(Duration::from_millis(100), gate.next_event())
            .await
            .is_err()
    );
    assert!(exit(child).await);
    let request = wire("submit_reminder_decision", &json!({"decision":"skip"}));
    assert_eq!(gate.wire_request(&request), json!({"answer":"continue"}));
    assert_eq!(gate.wire_request(&request), last_word::deny(UNCHECKED));
}

#[tokio::test]
async fn an_answer_after_the_deadline_denies_and_emits_cancellation() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let child = tool(&gate, "bash", json!({"command":"true"}), ROOT).await;
    let asked = permission(&mut gate).await;
    gate.held[0].deadline = Instant::now();
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(!exit(child).await);
    assert!(matches!(gate.next_event().await, Event::PermissionCancelled(id) if id == asked.id));
    assert_eq!(
        gate.wire_request(&wire("bash", &json!({"command":"true"}))),
        last_word::deny(UNCHECKED)
    );
}

#[tokio::test]
async fn unexpected_child_and_invalid_session_ids_are_denied() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), false);
    for session in [CHILD, "not-a-uuid"] {
        let child = tool(&gate, "bash", json!({"command":"true"}), session).await;
        assert!(
            time::timeout(Duration::from_millis(100), gate.next_event())
                .await
                .is_err()
        );
        assert!(!exit(child).await);
        assert_eq!(
            gate.wire_request(&wire("bash", &json!({"command":"true"}))),
            last_word::deny(UNCHECKED)
        );
    }
}

#[tokio::test]
async fn questions_pass_both_hooks_without_a_second_permission_card() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), false);
    let input = json!({"questions":[{"question":"Which option?"}]});
    let child = tool(&gate, "request_user_input", input.clone(), ROOT).await;
    assert!(
        time::timeout(Duration::from_millis(100), gate.next_event())
            .await
            .is_err()
    );
    assert!(exit(child).await);
    assert_eq!(
        gate.wire_request(&wire("request_user_input", &input)),
        json!({"answer":"continue"})
    );
}

#[tokio::test]
async fn shared_memory_mcp_is_not_mistaken_for_native_memory() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), false);
    let name = "mcp__ensemblr__ensemblr_save_memory";
    let input = json!({"text":"Example preference"});
    let child = tool(&gate, name, input.clone(), ROOT).await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(child).await);
    assert_eq!(
        gate.wire_request(&wire(name, &input)),
        json!({"answer":"continue"})
    );
}
