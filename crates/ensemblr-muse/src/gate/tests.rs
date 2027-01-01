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

/// The task Muse runs that child as.
const CHILD_TASK: &str = "item-of-the-child";

/// The root turn's made-up `UUIDv7` id.
const TURN: &str = "00000000-0000-7000-8000-000000000003";

/// Builds a gate under `directory` with optional native features, returning it ready for the root.
fn gate(directory: &Path, native: bool) -> Gate {
    let relay = HookRelay::open(Some(directory), "muse-test").unwrap();
    let mut settings = SpawnSettings::new("/work");
    settings.native_memory = native;
    settings.native_subagents = native;
    let mut gate = Gate::new(relay, &settings, None);
    gate.set_session_id(ROOT);
    gate.turn_started(TURN);
    if native {
        gate.child_started(CHILD, CHILD_TASK);
    }
    gate
}

/// Creates a valid last-word request for `tool` and `input` under the root session.
fn wire(tool: &str, input: &Value) -> Value {
    json!({"sessionId":ROOT, "turnId":TURN, "event":"preToolUse", "pluginId":"ensemblr", "hookId":"gate",
        "input":{"session":ROOT, "turn":TURN, "tool":tool,"input":input}})
}

/// Creates a last-word request for `tool` and `input` under the child turn.
fn child_wire(tool: &str, input: &Value) -> Value {
    let mut request = wire(tool, input);
    request["turnId"] = json!(CHILD);
    request["input"]["turn"] = json!(CHILD);
    request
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
        json!({"session_id": if session == CHILD { ROOT } else { session },
        "turn_id": if session == CHILD { CHILD } else { TURN },
        "tool_use_id":"use-1", "hook_event_name":"PreToolUse",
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

/// Pumps `gate` until automatic handling lets `child` exit, failing on an unexpected caller event.
async fn exit_pumping(gate: &mut Gate, child: Child) -> bool {
    time::timeout(Duration::from_secs(10), async {
        tokio::select! {
            output = child.wait_with_output() => output.unwrap().status.success(),
            event = gate.next_event() => panic!("unexpected caller event while waiting for automatic decision: {event:?}"),
        }
    }).await.expect("automatic gate handling and child exit")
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
    assert_eq!(asked.agent_id.as_deref(), Some(CHILD_TASK));
    assert_eq!(asked.tool_use_id.as_deref(), Some("use-1"));
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(!gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(shell).await);
    assert_eq!(
        gate.wire_request(&child_wire("bash", &json!({"command":"false"}))),
        last_word::deny(UNCHECKED)
    );
    assert_eq!(
        gate.wire_request(&child_wire("monitor", &json!({"command":"true"}))),
        last_word::deny(UNCHECKED)
    );
    assert_eq!(
        gate.wire_request(&child_wire(
            "bash",
            &json!({"command":"true", "workdir":"/else"})
        )),
        last_word::deny(UNCHECKED)
    );
    let request = child_wire("bash", &json!({"command":"true", "workdir":"/work"}));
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
    gate.turn_started(TURN);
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
        scope: Scope {
            session: ROOT.to_owned(),
            turn: TURN.to_owned(),
            agent_id: None,
        },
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
    gate.allowed.push(Approved {
        call: Call::parse(&json!("bash"), &json!({"command":"true"})).unwrap(),
        scope: Scope {
            session: ROOT.to_owned(),
            turn: TURN.to_owned(),
            agent_id: None,
        },
    });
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
        "read_memory",
        "add_memory",
        "edit_memory",
    ] {
        let child = tool(&gate, name, json!({}), ROOT).await;
        assert!(!exit_pumping(&mut gate, child).await);
        assert_eq!(gate.wire_request(&wire(name, &json!({})))["answer"], "deny");
    }
    for input in [
        json!({}),
        json!({"session_id":ROOT, "tool_name":"bash", "tool_input":{}}),
        json!({"session_id":ROOT,"tool_use_id":"id","tool_name":"bash","tool_input":null}),
    ] {
        let child = post(&gate, input).await;
        assert!(!exit_pumping(&mut gate, child).await);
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
    assert!(exit_pumping(&mut gate, child).await);
    let request = child_wire("submit_reminder_decision", &json!({"decision":"skip"}));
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
        assert!(!exit_pumping(&mut gate, child).await);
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
    assert!(exit_pumping(&mut gate, child).await);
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

#[tokio::test]
async fn turn_end_cancels_a_held_root_request_before_a_late_allow() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let child = tool(&gate, "bash", json!({"command":"true"}), ROOT).await;
    let asked = permission(&mut gate).await;
    gate.turn_ended();
    assert!(!gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(matches!(gate.next_event().await, Event::PermissionCancelled(id) if id == asked.id));
    assert!(!exit(child).await);
}

#[tokio::test]
async fn an_allowance_never_matches_another_turn_or_hook_identity() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let child = tool(&gate, "read_file", json!({"path":"file"}), ROOT).await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(child).await);
    let request = wire("read_file", &json!({"path":"file"}));
    for (field, value) in [
        ("turnId", "other-turn"),
        ("pluginId", "foreign"),
        ("hookId", "foreign"),
    ] {
        let mut bad = request.clone();
        bad[field] = json!(value);
        if field == "turnId" {
            bad["input"]["turn"] = json!(value);
        }
        assert_eq!(gate.wire_request(&bad), last_word::deny(UNCHECKED));
    }
    assert_eq!(gate.wire_request(&request), json!({"answer":"continue"}));
}

#[tokio::test]
async fn websocket_monitor_continues_exactly_without_environment_rewrite() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let input = json!({"ws":"wss://example.test/events"});
    let child = tool(&gate, "monitor", input.clone(), ROOT).await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(child).await);
    assert_eq!(
        gate.wire_request(&wire("monitor", &input)),
        json!({"answer":"continue"})
    );
}

#[tokio::test]
async fn live_child_requests_and_approvals_span_root_boundaries_then_end_with_the_child() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let child = tool(&gate, "read_file", json!({"path":"file"}), CHILD).await;
    let asked = permission(&mut gate).await;
    assert_eq!(asked.agent_id.as_deref(), Some(CHILD_TASK));
    gate.turn_ended();
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(child).await);
    gate.turn_started(TURN);
    assert_eq!(
        gate.wire_request(&wire("read_file", &json!({"path":"file"}))),
        last_word::deny(UNCHECKED)
    );
    assert_eq!(
        gate.wire_request(&child_wire("read_file", &json!({"path":"file"}))),
        json!({"answer":"continue"})
    );
    let child = tool(&gate, "read_file", json!({"path":"other"}), CHILD).await;
    let asked = permission(&mut gate).await;
    gate.child_ended(CHILD);
    assert!(!gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(matches!(gate.next_event().await, Event::PermissionCancelled(id) if id == asked.id));
    assert!(!exit(child).await);
    let child = tool(&gate, "read_file", json!({"path":"other"}), CHILD).await;
    assert!(!exit_pumping(&mut gate, child).await);
}

#[tokio::test]
async fn child_end_clears_an_unused_approval_and_session_replacement_cancels_every_held_scope() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let child = tool(&gate, "read_file", json!({"path":"file"}), CHILD).await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(child).await);
    gate.child_ended(CHILD);
    assert_eq!(
        gate.wire_request(&child_wire("read_file", &json!({"path":"file"}))),
        last_word::deny(UNCHECKED)
    );
    gate.child_started(CHILD, CHILD_TASK);
    let root = tool(&gate, "bash", json!({"command":"root"}), ROOT).await;
    let root_asked = permission(&mut gate).await;
    let child = tool(&gate, "bash", json!({"command":"child"}), CHILD).await;
    let child_asked = permission(&mut gate).await;
    gate.set_session_id(ROOT);
    for id in [&root_asked.id, &child_asked.id] {
        assert!(!gate.answer(id, &PermissionDecision::allow()));
        assert!(
            matches!(gate.next_event().await, Event::PermissionCancelled(cancelled) if &cancelled == id)
        );
    }
    assert!(!exit(root).await);
    assert!(!exit(child).await);
}

#[tokio::test]
async fn relay_calls_require_registered_turns_and_the_actual_parent_session() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    gate.set_session_id(ROOT);
    let child = tool(&gate, "bash", json!({"command":"true"}), ROOT).await;
    assert!(!exit_pumping(&mut gate, child).await);
    gate.turn_started(TURN);
    let child = tool(&gate, "bash", json!({"command":"true"}), CHILD).await;
    assert!(!exit_pumping(&mut gate, child).await);
    gate.child_started(CHILD, CHILD_TASK);
    let child = post(
        &gate,
        json!({"session_id":CHILD,"turn_id":CHILD,"tool_use_id":"id",
        "hook_event_name":"PreToolUse","tool_name":"bash","tool_input":{"command":"true"}}),
    )
    .await;
    assert!(!exit_pumping(&mut gate, child).await);
}

#[tokio::test]
async fn permission_uses_d1_canonical_input_but_wire_requires_the_original_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let original = json!({"path":"relative.txt", "offset":5});
    let child = tool(&gate, "read_file", original.clone(), ROOT).await;
    let asked = permission(&mut gate).await;
    assert_eq!(asked.tool_name, "Read");
    assert_eq!(
        asked.input,
        json!({"file_path":"/work/relative.txt", "offset":5})
    );
    assert!(gate.answer(
        &asked.id,
        &PermissionDecision::Allow {
            updated_input: Some(asked.input.clone())
        }
    ));
    assert!(exit(child).await);
    assert_eq!(
        gate.wire_request(&wire("read_file", &asked.input)),
        last_word::deny(UNCHECKED)
    );
    assert_eq!(
        gate.wire_request(&wire("read_file", &original)),
        json!({"answer":"continue"})
    );
}

#[tokio::test]
async fn bash_sandbox_override_keys_are_refused_before_permission_and_never_execute() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let marker = dir.path().join("must-not-exist");
    for input in [
        json!({"command":"true", "sandbox_permissions":"require_escalated"}),
        json!({"command":"true", "sandbox_permissions":null}),
        json!({"command":"true", "unix_socket_paths":[]}),
        json!({"command":"true", "unix_socket_paths":null}),
    ] {
        let mut child = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("{} && touch \"$1\"", gate.command()))
            .arg("ensemblr-gate-safety")
            .arg(&marker)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let raw = json!({"session_id":ROOT, "turn_id":TURN, "tool_use_id":"override-example",
            "hook_event_name":"PreToolUse", "tool_name":"bash", "tool_input":input});
        child
            .stdin
            .take()
            .unwrap()
            .write_all(raw.to_string().as_bytes())
            .await
            .unwrap();
        assert!(!exit_pumping(&mut gate, child).await);
        assert!(!marker.exists());
        let answer = gate.wire_request(&wire("bash", &input));
        assert_eq!(answer["answer"], "deny");
        let reason = answer["reason"].as_str().unwrap();
        assert!(reason.contains("sandbox_permissions"));
        assert!(reason.contains("unix_socket_paths"));
    }
}

/// Lets `gate` allow a reminder's decision in the turn `turn`, whose wire call never comes.
async fn abandon_reminder(gate: &mut Gate, turn: &str) {
    let hook = json!({"session_id":ROOT, "turn_id":turn, "tool_use_id":"reminder",
        "hook_event_name":"PreToolUse", "tool_name":"submit_reminder_decision",
        "tool_input":{"decision":"skip"}});
    let shell = post(gate, hook).await;
    assert!(exit_pumping(gate, shell).await);
}

#[tokio::test]
async fn abandoned_reminders_leave_the_next_turn_its_allowances_and_a_child_its_own() {
    const NEXT: &str = "00000000-0000-7000-8000-000000000004";
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let file = json!({"path":"file"});
    let child = tool(&gate, "read_file", file.clone(), CHILD).await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(child).await);
    for index in 1..MAX_ALLOWANCES {
        abandon_reminder(&mut gate, &format!("00000000-0000-7000-9000-{index:012}")).await;
    }
    gate.turn_ended();
    gate.turn_started(NEXT);

    let root = post(
        &gate,
        json!({"session_id":ROOT, "turn_id":NEXT, "tool_use_id":"use-2",
            "hook_event_name":"PreToolUse", "tool_name":"read_file", "tool_input":file}),
    )
    .await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));

    assert!(exit(root).await, "the approved call had no room");
    assert_eq!(
        gate.wire_request(&child_wire("read_file", &json!({"path":"file"}))),
        json!({"answer":"continue"})
    );
}

#[tokio::test]
async fn the_shell_and_login_the_model_chose_are_part_of_the_request_and_the_approval() {
    let dir = tempfile::tempdir().unwrap();
    let mut gate = gate(dir.path(), true);
    let plain = json!({"command":"make", "shell":"/bin/zsh"});
    let login = json!({"command":"make", "shell":"/bin/zsh", "login":true});
    let mut shown = Vec::new();
    for input in [&plain, &login] {
        let shell = tool(&gate, "bash", input.clone(), ROOT).await;
        let asked = permission(&mut gate).await;
        shown.push(asked.input.clone());
        assert!(gate.answer(&asked.id, &PermissionDecision::deny("no")));
        assert!(!exit(shell).await);
    }
    assert_eq!(shown, [plain.clone(), login.clone()]);

    let shell = tool(&gate, "bash", plain.clone(), ROOT).await;
    let asked = permission(&mut gate).await;
    assert!(gate.answer(&asked.id, &PermissionDecision::allow()));
    assert!(exit(shell).await);
    assert_eq!(
        gate.wire_request(&wire("bash", &login)),
        last_word::deny(UNCHECKED)
    );
    assert_eq!(
        gate.wire_request(&wire("bash", &plain))["answer"],
        "rewrite"
    );
}
