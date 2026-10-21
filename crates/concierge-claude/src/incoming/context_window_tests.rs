//! Reading the context window's fill from the recordings in
//! `tests/fixtures/` and from a compaction recorded live.

use concierge_harness::{
    AssistantMessage, Compaction, Event, SystemMessage, TurnResult, context_window,
};
use serde_json::{Value, json};

use super::{Incoming, parse_line};

const SESSION: &str = include_str!("../../tests/fixtures/session.jsonl");

/// What Claude Code 2.1.292 wrote when `/compact` ran on a short session.
const COMPACT_BOUNDARY: &str = r#"{"type":"system","subtype":"compact_boundary","session_id":"0dff0dbb-5db4-45b8-820f-f2e85a08ace1","uuid":"7d2c1f8e-3a42-4f0e-9a7b-2b0c5d6e8f90","compact_metadata":{"trigger":"manual","pre_tokens":48396,"post_tokens":19848,"cumulative_dropped_tokens":28548,"duration_ms":17994},"logical_parent_uuid":"c33b9b19-31b8-4619-8e4d-799645b6dda3"}"#;

fn events(fixture: &str) -> Vec<Event> {
    fixture
        .lines()
        .filter_map(|line| match parse_line(line).unwrap() {
            Incoming::Event(event) => Some(*event),
            _ => None,
        })
        .collect()
}

fn event(value: &Value) -> Event {
    match parse_line(&value.to_string()).unwrap() {
        Incoming::Event(event) => *event,
        other => panic!("not an event: {other:?}"),
    }
}

fn assistant_messages(fixture: &str) -> Vec<AssistantMessage> {
    events(fixture)
        .into_iter()
        .filter_map(|event| match event {
            Event::Assistant(message) => Some(message),
            _ => None,
        })
        .collect()
}

fn results(fixture: &str) -> Vec<TurnResult> {
    events(fixture)
        .into_iter()
        .filter_map(|event| match event {
            Event::Result(result) => Some(result),
            _ => None,
        })
        .collect()
}

fn system(value: &Value) -> SystemMessage {
    match event(value) {
        Event::System(system) => system,
        other => panic!("not a system message: {other:?}"),
    }
}

#[test]
fn an_assistant_message_fills_the_window_with_its_input_and_both_cache_counts() {
    let first = &assistant_messages(SESSION)[0];

    // 10 input, 14,914 read from the cache and 23,824 written to it.
    assert_eq!(first.context_window_used(), Some(10 + 14_914 + 23_824));
}

#[test]
fn a_later_message_in_the_session_reports_the_conversation_grown() {
    let used: Vec<u64> = assistant_messages(SESSION)
        .iter()
        .filter_map(AssistantMessage::context_window_used)
        .collect();

    assert!(used.len() > 2, "{used:?}");
    assert!(used.last() > used.first(), "{used:?}");
}

#[test]
fn an_assistant_message_without_usage_fills_nothing() {
    let synthetic = event(&json!({
        "type": "assistant",
        "message": {
            "id": "m", "model": "<synthetic>",
            "content": [{ "type": "text", "text": "Not logged in" }],
            "usage": { "input_tokens": 0, "output_tokens": 0 },
        },
        "session_id": "s",
    }));
    let bare = event(&json!({
        "type": "assistant",
        "message": { "id": "m", "model": "claude-haiku-4-5", "content": [] },
        "session_id": "s",
    }));

    for message in [synthetic, bare] {
        let Event::Assistant(message) = message else {
            panic!("not an assistant message");
        };
        assert_eq!(message.context_window_used(), None);
    }
}

#[test]
fn a_result_names_the_window_of_the_model_that_wrote_the_turn() {
    let result = &results(SESSION)[0];

    assert_eq!(
        result.context_window("claude-haiku-4-5-20251001"),
        Some(200_000)
    );
}

#[test]
fn a_result_with_several_models_picks_the_one_asked_for() {
    let Event::Result(result) = event(&json!({
        "type": "result", "subtype": "success", "session_id": "s",
        "modelUsage": {
            "claude-haiku-4-5-20251001": { "contextWindow": 200_000, "canonicalModel": "claude-haiku-4-5" },
            "claude-opus-5-5": { "contextWindow": 1_000_000, "canonicalModel": "claude-opus-5-5" },
        },
    })) else {
        panic!("not a result");
    };

    assert_eq!(result.context_window("claude-opus-5-5"), Some(1_000_000));
    assert_eq!(
        result.context_window("claude-haiku-4-5-20251001"),
        Some(200_000)
    );
    // Neither entry is this model, and there are two to choose from.
    assert_eq!(result.context_window("claude-sonnet-5-5"), None);
}

#[test]
fn a_result_finds_a_model_by_its_canonical_id() {
    let Event::Result(result) = event(&json!({
        "type": "result", "subtype": "success", "session_id": "s",
        "modelUsage": {
            "us.anthropic.claude-opus-5-5": { "contextWindow": 1_000_000, "canonicalModel": "claude-opus-5-5" },
            "claude-haiku-4-5": { "contextWindow": 200_000, "canonicalModel": "claude-haiku-4-5" },
        },
    })) else {
        panic!("not a result");
    };

    assert_eq!(
        result.context_window("claude-opus-5-5-20260901"),
        Some(1_000_000)
    );
}

#[test]
fn a_result_with_one_model_of_the_family_names_its_window_by_its_alias() {
    let result = &results(SESSION)[0];

    assert_eq!(result.context_window("haiku"), Some(200_000));
}

#[test]
fn a_result_finds_a_model_by_its_canonical_id_among_other_families() {
    let Event::Result(result) = event(&json!({
        "type": "result", "subtype": "success", "session_id": "s",
        "modelUsage": {
            "claude-haiku-4-5-20251001": { "contextWindow": 200_000, "canonicalModel": "claude-haiku-4-5" },
            "us.anthropic.claude-sonnet-5-5-v1:0": { "contextWindow": 1_000_000, "canonicalModel": "claude-sonnet-5-5" },
        },
    })) else {
        panic!("not a result");
    };

    assert_eq!(result.context_window("claude-sonnet-5-5"), Some(1_000_000));
}

#[test]
fn a_lone_entry_of_the_same_family_names_the_window() {
    let Event::Result(result) = event(&json!({
        "type": "result", "subtype": "success", "session_id": "s",
        "modelUsage": {
            "us.anthropic.claude-opus-5-5-v1:0": { "contextWindow": 1_000_000 },
        },
    })) else {
        panic!("not a result");
    };

    assert_eq!(result.context_window("opus[1m]"), Some(1_000_000));
    assert_eq!(result.context_window("claude-opus-5-5"), Some(1_000_000));
}

#[test]
fn a_lone_entry_of_another_family_names_no_window() {
    // After a restart, a turn whose only call was Claude Code's own
    // background call on Haiku: its window isn't the Opus Task's.
    let Event::Result(result) = event(&json!({
        "type": "result", "subtype": "success", "session_id": "s",
        "modelUsage": {
            "claude-haiku-4-5-20251001": { "contextWindow": 200_000, "canonicalModel": "claude-haiku-4-5" },
        },
    })) else {
        panic!("not a result");
    };

    assert_eq!(result.context_window("claude-opus-5-5"), None);
    assert_eq!(result.context_window(""), None);
}

#[test]
fn a_result_without_model_usage_names_no_window() {
    let Event::Result(result) = event(&json!({
        "type": "result", "subtype": "success", "session_id": "s",
    })) else {
        panic!("not a result");
    };

    assert_eq!(result.context_window("claude-opus-5-5"), None);
}

#[test]
fn a_compact_boundary_says_how_much_the_compaction_left() {
    let boundary = system(&serde_json::from_str(COMPACT_BOUNDARY).unwrap());

    assert!(boundary.is_compact_boundary());
    assert_eq!(
        boundary.compaction(),
        Some(Compaction {
            before: Some(48_396),
            after: Some(19_848),
        })
    );
}

#[test]
fn a_compact_boundary_without_metadata_is_still_a_compaction() {
    let boundary = system(&json!({
        "type": "system", "subtype": "compact_boundary", "session_id": "s",
    }));

    assert_eq!(
        boundary.compaction(),
        Some(Compaction {
            before: None,
            after: None,
        })
    );
}

#[test]
fn other_system_messages_are_no_compaction() {
    let status = system(&json!({
        "type": "system", "subtype": "status", "status": "compacting", "session_id": "s",
    }));

    assert!(!status.is_compact_boundary());
    assert_eq!(status.compaction(), None);
}

#[test]
fn the_models_claude_code_gives_a_million_tokens_get_a_million() {
    for model in [
        "claude-opus-5-5",
        "claude-sonnet-5-5",
        "claude-fable-5-1",
        "claude-opus-4-7",
        "claude-sonnet-4-6[1m]",
        "Claude-Opus-4-6[1M]",
    ] {
        assert_eq!(context_window(model), 1_000_000, "{model}");
    }
}

#[test]
fn the_other_models_get_two_hundred_thousand() {
    for model in [
        "claude-haiku-4-5-20251001",
        "claude-opus-4-5",
        "claude-sonnet-4-6",
        "opus",
        "",
    ] {
        assert_eq!(context_window(model), 200_000, "{model}");
    }
}
