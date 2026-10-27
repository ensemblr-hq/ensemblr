//! The gate's `hook_callback`s (phase 11, D9), from the fixture written
//! from Claude Code 2.1.310's shapes.

use ensemblr_harness::Event;
use serde_json::{Value, json};

use crate::incoming::{Incoming, parse_line};

const CALLBACKS: &str = include_str!("../../tests/fixtures/hook-callback.jsonl");

fn gates() -> Vec<ensemblr_harness::PermissionRequest> {
    CALLBACKS
        .lines()
        .map(|line| match parse_line(line).unwrap() {
            Incoming::Event(event) => match *event {
                Event::ToolGate(request) => request,
                other => panic!("not a gate: {other:?}"),
            },
            other => panic!("not an event: {other:?}"),
        })
        .collect()
}

#[test]
fn each_hook_callback_is_the_call_it_asks_about() {
    let gates = gates();

    let named: Vec<_> = gates
        .iter()
        .map(|gate| (gate.tool_name.as_str(), gate.agent_id.as_deref()))
        .collect();
    assert_eq!(
        named,
        [
            ("Read", None),
            ("Bash", Some("a5eaf6e7bd04c3215")),
            ("mcp__notes__search", None),
            ("ExitPlanMode", None),
        ]
    );
    let read = &gates[0];
    assert_eq!(read.id.as_str(), "5c0d2b8e-4a1f-4f7e-9a0b-0d6a4b7f1a01");
    assert_eq!(
        read.input,
        json!({"file_path": "/home/user/tasks/fixture/notes.md"})
    );
    assert_eq!(
        read.tool_use_id.as_deref(),
        Some("toolu_01Hk4mWq2Zr8Xb9Yc3Vd5Ef6")
    );
    assert_eq!(read.extra["hook_event_name"], "PreToolUse");
    assert!(
        gates[3].input["plan"]
            .as_str()
            .unwrap()
            .starts_with("# Sort")
    );
}

#[test]
fn a_callback_that_isnt_the_gates_is_turned_down() {
    let mut other: Value = serde_json::from_str(CALLBACKS.lines().next().unwrap()).unwrap();
    other["request"]["callback_id"] = json!("someone-else");
    let mut toolless = other.clone();
    toolless["request"]["callback_id"] = json!("ensemblr-gate");
    toolless["request"]["input"]
        .as_object_mut()
        .unwrap()
        .remove("tool_name");

    for line in [other, toolless] {
        let Incoming::ControlRequest(request) = parse_line(&line.to_string()).unwrap() else {
            panic!("{line} was taken as the gate's");
        };
        assert_eq!(request.subtype, "hook_callback");
    }
}
