//! Never ask, why a prompt asks, "Allow for the rest of this Task" and the
//! history line of a prompt that ended, on the wire (ADR 0084).

use super::{TASK, Update, round_trip, task};
use crate::request::Request;
use crate::task::{EntryKind, PermissionAnswer, PermissionPrompt, PromptAgent, Resolution};
use concierge_core::{ApprovalMode, AskReason, Harness};
use serde_json::json;

fn delete_prompt() -> PermissionPrompt {
    PermissionPrompt {
        request: "r1".to_owned(),
        tool: "Bash".to_owned(),
        display_name: None,
        description: Some("Remove the old archive".to_owned()),
        input: r#"{"command":"rm -r archive"}"#.to_owned(),
        reason: None,
        blocked_path: None,
        why: AskReason::PermanentDelete,
        trigger: Some("rm -r archive".to_owned()),
        allow_for_task: Some("rm".to_owned()),
        agent: None,
    }
}

#[test]
fn never_ask_is_written_as_never_ask() {
    let request = Request::SetApprovalMode {
        task: task(),
        approval_mode: ApprovalMode::NeverAsk,
    };

    assert_eq!(
        round_trip(&request),
        json!({"type": "set_approval_mode", "task": TASK, "approval_mode": "never_ask"})
    );
}

#[test]
fn allowing_for_the_rest_of_the_task_is_its_own_answer() {
    let request = Request::AnswerPermission {
        task: task(),
        request: "r1".to_owned(),
        answer: PermissionAnswer::AllowForTask,
    };

    assert_eq!(
        round_trip(&request)["answer"],
        json!({"answer": "allow_for_task"})
    );
}

#[test]
fn a_prompt_carries_why_it_asks_what_made_it_ask_and_the_offer() {
    let json = round_trip(&Update::PermissionRequested {
        prompt: delete_prompt(),
    });

    assert_eq!(json["prompt"]["why"], json!("permanent_delete"));
    assert_eq!(json["prompt"]["trigger"], json!("rm -r archive"));
    assert_eq!(json["prompt"]["allow_for_task"], json!("rm"));
}

#[test]
fn a_prompt_without_a_trigger_or_offer_leaves_both_out() {
    let prompt = PermissionPrompt {
        why: AskReason::ApprovalMode,
        trigger: None,
        allow_for_task: None,
        ..delete_prompt()
    };

    let json = round_trip(&prompt);

    assert_eq!(json["why"], json!("approval_mode"));
    assert!(json.get("trigger").is_none(), "{json}");
    assert!(json.get("allow_for_task").is_none(), "{json}");
}

#[test]
fn every_reason_and_resolution_survives_the_wire() {
    for why in [
        AskReason::ApprovalMode,
        AskReason::PermanentDelete,
        AskReason::OutsideAccessLevel,
        AskReason::ConnectorAsksFirst,
    ] {
        for resolution in [
            Resolution::Allowed,
            Resolution::AllowedForTask,
            Resolution::Denied,
            Resolution::Withdrawn,
        ] {
            round_trip(&EntryKind::PermissionAsked {
                call: Some("toolu_1".to_owned()),
                tool: "Bash".to_owned(),
                why,
                trigger: Some("rm -r archive".to_owned()),
                deleter: Some("rm".to_owned()),
                resolution,
            });
        }
    }
    assert_eq!(
        round_trip(&Update::PermissionResolved {
            request: "r1".to_owned(),
            resolution: Resolution::AllowedForTask,
        })["resolution"],
        json!("allowed_for_task")
    );
}

#[test]
fn a_prompt_that_ended_is_tagged_and_names_its_reason_in_snake_case() {
    let json = round_trip(&EntryKind::PermissionAsked {
        call: None,
        tool: "mcp__slack__post".to_owned(),
        why: AskReason::ConnectorAsksFirst,
        trigger: Some("Slack".to_owned()),
        deleter: None,
        resolution: Resolution::Denied,
    });

    assert_eq!(
        json,
        json!({
            "type": "permission_asked",
            "tool": "mcp__slack__post",
            "why": "connector_asks_first",
            "trigger": "Slack",
            "resolution": "denied",
        })
    );
}

#[test]
fn a_prompt_names_the_subagent_that_asks_and_its_harness() {
    let agent = PromptAgent {
        call: "toolu_start".to_owned(),
        description: Some("Check the totals".to_owned()),
        harness: Harness::Codex,
    };

    assert_eq!(
        round_trip(&agent),
        json!({"call": "toolu_start", "description": "Check the totals", "harness": "codex"})
    );
}

#[test]
fn an_entry_names_the_harness_and_model_of_the_agent_a_call_started() {
    let started = |model: Option<&str>| EntryKind::AgentStarted {
        call: "toolu_start".to_owned(),
        harness: Harness::Codex,
        model: model.map(str::to_owned),
        description: "Check the totals".to_owned(),
    };

    assert_eq!(
        round_trip(&started(Some("gpt-6.3-astra"))),
        json!({
            "type": "agent_started",
            "call": "toolu_start",
            "harness": "codex",
            "model": "gpt-6.3-astra",
            "description": "Check the totals",
        })
    );
    assert!(round_trip(&started(None)).get("model").is_none());
}
