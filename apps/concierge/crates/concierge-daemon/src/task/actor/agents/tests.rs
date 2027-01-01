//! Tests of what the actor keeps of its agents, and of how it makes what
//! their Harnesses say the Task's.

use std::path::PathBuf;

use concierge_core::{Harness, SessionId};
use concierge_protocol::ModelOption;
use ensemblr_harness::{
    AssistantMessage, ContentBlock, Event, PermissionRequest, PermissionRequestId, UserMessage,
};
use serde_json::{Value, json};
use tokio::sync::oneshot;
use uuid::Uuid;

use super::relabel::relabeled;
use super::{Agent, Agents, End, Ended, Waiter, told};
use crate::agents::{Answer, SEND_TOOL, START_TOOL};

/// An agent called `id` whose last stint ended as `how`, which the Task's
/// agent doesn't know.
fn ended(id: &str, how: End) -> Agent {
    Agent {
        id: id.to_owned(),
        harness: Harness::Codex,
        model: None,
        description: "Check the totals".to_owned(),
        session: SessionId::from_uuid(Uuid::from_u128(1)),
        state: PathBuf::from("/data/agents/t/a"),
        resumable: true,
        stint: None,
        ended: Some(Ended { how, told: false }),
        ending: None,
    }
}

/// A message of Claude's with the call `id` of `tool` with `input`.
fn calling(id: &str, tool: &str, input: &Value) -> AssistantMessage {
    serde_json::from_value(json!({
        "message": {"id": "m", "content": [
            {"type": "tool_use", "id": id, "name": tool, "input": input},
        ]},
        "session_id": "00000000-0000-0000-0000-000000000001",
        "parent_tool_use_id": null,
    }))
    .unwrap()
}

/// The result of the call `id`.
fn answering(id: &str) -> UserMessage {
    serde_json::from_value(json!({
        "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": id, "content": "Started"},
        ]},
        "session_id": "00000000-0000-0000-0000-000000000001",
        "parent_tool_use_id": null,
    }))
    .unwrap()
}

#[test]
fn a_call_is_found_by_its_arguments_and_only_then_by_its_age() {
    let start = "mcp__concierge-agents__start_agent";
    let (first, second) = (json!({"prompt": "a"}), json!({"prompt": "b"}));
    let mut agents = Agents::default();
    agents.called(&calling("one", start, &first));
    agents.called(&calling("two", start, &second));
    agents.called(&calling("other", "mcp__github__start_agent", &first));
    agents.called(&calling(
        "wait",
        "mcp__concierge-agents__wait_for_agents",
        &first,
    ));

    assert_eq!(
        agents.claim(START_TOOL, &second, true).as_deref(),
        Some("two")
    );
    assert_eq!(agents.claim(START_TOOL, &second, true), None);
    assert_eq!(agents.claim(SEND_TOOL, &first, false), None);
    assert_eq!(
        agents.claim(START_TOOL, &second, false).as_deref(),
        Some("one")
    );
    assert_eq!(agents.claim(START_TOOL, &first, false), None);
}

#[test]
fn only_the_result_that_says_an_agent_started_is_left_out() {
    let mut agents = Agents::default();
    agents.called(&calling(
        "refused",
        "mcp__concierge-agents__start_agent",
        &json!({}),
    ));
    agents.launching.insert("started".to_owned());

    assert_eq!(agents.launches_in(&answering("started")), ["started"]);
    assert_eq!(
        agents.launches_in(&answering("started")),
        Vec::<String>::new()
    );
    assert_eq!(
        agents.launches_in(&answering("refused")),
        Vec::<String>::new()
    );
    // A call with a result starts nothing any more.
    assert_eq!(agents.claim(START_TOOL, &json!({}), false), None);
}

#[test]
fn each_ending_is_told_once_and_a_stopped_agent_keeps_nobody_at_work() {
    let mut agents = Agents {
        known: vec![
            ended("agent-1", End::Done("42".to_owned())),
            ended("agent-2", End::Stopped),
        ],
        ..Agents::default()
    };
    assert!(agents.is_busy());

    let told = agents.tell_all().unwrap();

    assert!(told.contains("agent-1") && told.contains("42"), "{told}");
    assert!(
        told.contains("agent-2") && told.contains("stopped"),
        "{told}"
    );
    assert!(!agents.is_busy());
    assert_eq!(agents.tell_all(), None);
    agents.known = vec![ended("agent-3", End::Stopped)];
    assert!(!agents.is_busy(), "a stopped agent owes no answer");
}

#[test]
fn a_caller_that_hung_up_takes_no_answer_with_it() {
    let mut agents = Agents {
        known: vec![ended("agent-1", End::Done("42".to_owned()))],
        ..Agents::default()
    };
    let waiter = |answer| Waiter {
        agents: vec!["agent-1".to_owned()],
        answer,
    };
    let (gone, _) = oneshot::channel();
    let (answer, mut answered) = oneshot::channel();
    agents.waiting = vec![waiter(gone), waiter(answer)];

    agents.answer_waiting();

    let Ok(Answer::Said(said)) = answered.try_recv() else {
        panic!("the caller that waits got no answer");
    };
    assert!(said.contains("42"), "{said}");
    assert!(agents.waiting.is_empty());
}

#[test]
fn what_an_agent_says_goes_under_its_call_and_its_ids_are_its_own() {
    let call = calling("1", "Bash", &json!({"command": "ls"}));
    let Event::Assistant(message) = relabeled(Event::Assistant(call), "agent-1", "toolu_a") else {
        panic!("not a message any more");
    };
    assert_eq!(message.parent_tool_use_id.as_deref(), Some("toolu_a"));
    let [ContentBlock::ToolUse { id, .. }] = &message.message.content[..] else {
        panic!("{:?}", message.message.content);
    };
    assert_eq!(id, "toolu_a/1");

    let asked = PermissionRequest {
        id: PermissionRequestId::new("r".to_owned()),
        tool_name: "Bash".to_owned(),
        input: json!({"command": "ls"}),
        tool_use_id: Some("1".to_owned()),
        display_name: None,
        description: None,
        decision_reason: None,
        blocked_path: None,
        agent_id: None,
        extra: serde_json::Map::new(),
    };
    let Event::PermissionRequest(asked) =
        relabeled(Event::PermissionRequest(asked), "agent-1", "toolu_a")
    else {
        panic!("not a request any more");
    };
    assert_eq!(asked.tool_use_id.as_deref(), Some("toolu_a/1"));
    assert_eq!(asked.agent_id.as_deref(), Some("agent-1"));
}

/// The model `value`, called `name`.
fn model(value: &str, name: &str, is_default: bool) -> ModelOption {
    serde_json::from_value(json!({
        "value": value, "display_name": name, "is_default": is_default,
    }))
    .unwrap()
}

#[test]
fn a_harness_is_listed_with_its_models_or_why_it_cant_be_used() {
    let offered = [
        model("default", "Default", false),
        model("opus", "Opus 5.6", true),
        model("haiku", "haiku", false),
    ];
    let own = Harness::ClaudeCode;

    assert_eq!(
        told::harness_line(own, own, true, &offered),
        "- claude-code: Claude Code, this Task's own. Models: opus (Opus 5.6, the default), haiku."
    );
    assert_eq!(
        told::harness_line(Harness::Codex, own, true, &offered[..1]),
        "- codex: Codex. It hasn't said which models it has yet."
    );
    assert_eq!(
        told::harness_line(Harness::Pi, own, false, &[]),
        "- pi: Pi isn't installed on this computer."
    );
    assert_eq!(
        told::not_offered(own, "gpt", &offered),
        "Claude Code doesn't offer the model \"gpt\". It offers: opus, haiku."
    );
}
