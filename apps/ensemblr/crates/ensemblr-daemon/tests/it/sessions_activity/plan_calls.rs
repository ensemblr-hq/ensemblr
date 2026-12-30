//! A plan posted to the control server with the token of a Claude Code
//! Session: taken only once the gate has passed the root's own call, and
//! only in that turn (ADR 0321). Plan Mode is off, so a plan that was taken
//! is answered with that.

use std::fs;
use std::path::Path;
use std::time::Duration;

use ensemblr_policy::reason::{NOT_PLANNING, PLAN_UNMATCHED};
use serde_json::{Value, json};

use super::{CLAUDE, PATIENCE, clear_over, marked, running};

/// The input of the root's call and of every post.
fn plan() -> Value {
    json!({"title": "Parser", "plan": "1. Read it."})
}

/// The line on which Claude Code asks the gate about the root's call.
fn hook_line() -> String {
    json!({"type": "control_request", "request_id": "fixture-hook", "request": {
        "subtype": "hook_callback",
        "callback_id": "ensemblr-gate",
        "tool_use_id": "fixture-call",
        "input": {
            "hook_event_name": "PreToolUse",
            "tool_name": "mcp__ensemblr__ensemblr_exit_plan_mode",
            "tool_input": plan(),
            "tool_use_id": "fixture-call",
        },
    }})
    .to_string()
}

/// Has the fixture in `bin` print `lines`.
fn print(bin: &Path, lines: &[&str]) {
    fs::write(bin.join("activity-staged"), lines.join("\n")).unwrap();
    fs::rename(bin.join("activity-staged"), bin.join("activity-events")).unwrap();
}

/// Posts [`plan`] to `/invoke` with the token the fixture in `bin` was
/// started with. Returns the answer's body.
async fn post(bin: &Path) -> String {
    marked(&bin.join("control")).await;
    let control = fs::read_to_string(bin.join("control")).unwrap();
    let (url, token) = control.trim().split_once('\n').unwrap();
    let (url, token) = (format!("{url}/invoke"), format!("Bearer {token}"));
    let body = json!({"op": "exitPlanMode", "args": plan()}).to_string();
    tokio::task::spawn_blocking(move || {
        let config = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(PATIENCE))
            .http_status_as_error(false);
        let agent: ureq::Agent = config.build().into();
        let request = agent
            .post(url)
            .header("Authorization", token)
            .header("Content-Type", "application/json");
        let mut answer = request.send(body).unwrap();
        answer.body_mut().read_to_string().unwrap()
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn a_posted_plan_is_taken_once_after_claude_codes_hook_passed_it() {
    let (_fixture, _daemon, bin, _session) = running(CLAUDE, &["activity-test"]).await;
    let before = post(&bin).await;
    assert!(before.contains(PLAN_UNMATCHED), "{before}");

    print(&bin, &[&hook_line()]);

    tokio::time::timeout(PATIENCE, async {
        while !post(&bin).await.contains(NOT_PLANNING) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let again = post(&bin).await;
    assert!(again.contains(PLAN_UNMATCHED), "{again}");
}

#[tokio::test]
async fn a_call_the_gate_passed_is_forgotten_when_its_turn_ends() {
    const RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false,"result":"","duration_ms":1,"num_turns":1,"usage":{}}"#;
    const AFTER: &str =
        r#"{"type":"system","subtype":"local_command_output","content":"Goal cleared"}"#;
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["activity-test"]).await;

    print(&bin, &[&hook_line(), RESULT, AFTER]);
    clear_over(&daemon, session).await;

    let late = post(&bin).await;
    assert!(late.contains(PLAN_UNMATCHED), "{late}");
}
