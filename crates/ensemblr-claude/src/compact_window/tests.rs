//! The compaction window from `get_settings`, and what it caps.

use ensemblr_harness::{AssistantMessage, Event, TurnResult};
use serde_json::{Value, json};

use super::{CompactWindow, canonical, variable_tokens};
use crate::incoming::{Incoming, parse_line};

fn event(value: &Value) -> Event {
    match parse_line(&value.to_string()).unwrap() {
        Incoming::Event(event) => *event,
        other => panic!("not an event: {other:?}"),
    }
}

fn answer(model: &str) -> Event {
    event(&json!({
        "type": "assistant",
        "session_id": "s",
        "parent_tool_use_id": null,
        "message": {
            "id": "m1", "model": model, "content": [],
            "usage": {"input_tokens": 3, "cache_read_input_tokens": 40_000},
        },
    }))
}

fn result(model: &str, window: u64) -> Event {
    event(&json!({
        "type": "result", "subtype": "success", "is_error": false,
        "session_id": "s",
        "modelUsage": {model: {"contextWindow": window}},
    }))
}

fn stated(event: &Event) -> Option<u64> {
    match event {
        Event::Assistant(answer) => AssistantMessage::context_window(answer),
        _ => None,
    }
}

fn named(event: &Event, model: &str) -> Option<u64> {
    match event {
        Event::Result(result) => TurnResult::context_window(result, model),
        _ => None,
    }
}

fn settings(effective: &Value) -> Value {
    json!({"effective": effective, "applied": {"model": "claude-opus-5-5"}})
}

#[test]
fn the_top_level_setting_caps_the_window_an_answer_and_a_result_state() {
    let mut window =
        CompactWindow::from_settings(&settings(&json!({"autoCompactWindow": 750_000})), None);

    let mut first = answer("claude-opus-5-5");
    window.apply(&mut first);
    assert_eq!(stated(&first), Some(750_000));

    let mut ended = result("claude-opus-5-5", 1_000_000);
    window.apply(&mut ended);
    assert_eq!(named(&ended, "claude-opus-5-5"), Some(750_000));

    // A smaller window than the cap stands.
    let mut haiku = result("claude-haiku-4-5", 200_000);
    window.apply(&mut haiku);
    assert_eq!(named(&haiku, "claude-haiku-4-5"), Some(200_000));
}

#[test]
fn an_answer_after_a_result_states_the_window_the_result_named() {
    let mut window =
        CompactWindow::from_settings(&settings(&json!({"autoCompactWindow": 750_000})), None);
    // The name says 200,000; the result says a million.
    window.apply(&mut result("claude-sonnet-4-6", 1_000_000));

    let mut next = answer("claude-sonnet-4-6");
    window.apply(&mut next);
    assert_eq!(stated(&next), Some(750_000));
}

#[test]
fn a_model_setting_beats_the_top_level_one_and_auto_leaves_the_window_alone() {
    let effective = json!({
        "autoCompactWindow": 750_000,
        "modelSettings": {
            "claude-opus-5-5": {"autoCompactWindow": 500_000},
            "claude-sonnet-5": {"autoCompactWindow": "auto"},
        },
    });
    let mut window = CompactWindow::from_settings(&settings(&effective), None);

    let mut opus = answer("claude-opus-5-5-20261001");
    window.apply(&mut opus);
    assert_eq!(stated(&opus), Some(500_000));

    let mut sonnet = result("claude-sonnet-5", 1_000_000);
    window.apply(&mut sonnet);
    assert_eq!(named(&sonnet, "claude-sonnet-5"), Some(1_000_000));
}

#[test]
fn the_variable_beats_every_setting_and_the_settings_env_beats_the_inherited_one() {
    let effective = json!({
        "autoCompactWindow": 750_000,
        "env": {"CLAUDE_CODE_AUTO_COMPACT_WINDOW": "400k"},
    });
    let mut window = CompactWindow::from_settings(&settings(&effective), Some("600000"));
    let mut opus = answer("claude-opus-5-5");
    window.apply(&mut opus);
    assert_eq!(stated(&opus), Some(400_000));

    let mut inherited = CompactWindow::from_settings(&settings(&json!({})), Some("600000"));
    let mut opus = answer("claude-opus-5-5");
    inherited.apply(&mut opus);
    assert_eq!(stated(&opus), Some(600_000));
}

#[test]
fn without_a_cap_nothing_changes() {
    for effective in [
        json!({}),
        json!({"autoCompactWindow": "auto"}),
        json!({"autoCompactWindow": 5}),
    ] {
        let mut window = CompactWindow::from_settings(&settings(&effective), None);
        let mut opus = answer("claude-opus-5-5");
        window.apply(&mut opus);
        assert_eq!(stated(&opus), None, "{effective}");
        let mut ended = result("claude-opus-5-5", 1_000_000);
        window.apply(&mut ended);
        assert_eq!(named(&ended, "claude-opus-5-5"), Some(1_000_000));
    }
}

#[test]
fn the_variable_reads_digits_with_a_unit_held_to_claude_codes_bounds() {
    assert_eq!(variable_tokens("750000"), Some(750_000));
    assert_eq!(variable_tokens(" 750K "), Some(750_000));
    assert_eq!(variable_tokens("1m"), Some(1_000_000));
    assert_eq!(variable_tokens("5"), Some(100_000));
    assert_eq!(variable_tokens("2m"), Some(1_000_000));
    assert_eq!(variable_tokens("lots"), None);
    assert_eq!(variable_tokens(""), None);
}

#[test]
fn a_model_reads_as_modelsettings_keys_it() {
    for spelling in [
        "claude-opus-4-5",
        "Claude-Opus-4-5[1m]",
        "claude-opus-4-5-20251101",
        "us.anthropic.claude-opus-4-5-20251101-v1:0",
        "claude-opus-4-5@20251101",
    ] {
        assert_eq!(canonical(spelling), "claude-opus-4-5", "{spelling}");
    }
    assert_eq!(canonical("claude-opus-5-5"), "claude-opus-5-5");
}
