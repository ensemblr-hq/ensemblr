//! Regression checks for child settlement and manual operations.

use super::*;

#[test]
fn a_drained_child_waits_for_the_parent_result_in_either_order() {
    for result_first in [false, true] {
        let mut translator = with_child();
        let result = json!({"item": {"itemId":"result-a", "kind":"subagentResult", "subagentId":"a", "resultStatus":"failed", "text":"Could not finish"}});
        let first = if result_first {
            translator.notification("item/completed", &result)
        } else {
            translator.child_ended("a")
        };
        assert_eq!(outcomes(&first), []);
        translator.child_item(
            "a",
            &json!({"itemId":"last-answer", "kind":"agentMessage", "text":"Child transcript tail"}),
        );
        let last = if result_first {
            translator.child_ended("a")
        } else {
            translator.notification("item/completed", &result)
        };
        assert_eq!(outcomes(&last), [BackgroundOutcome::Failed]);
        assert!(
            matches!(&last[0], Event::Background(Background::Ended(task)) if task.summary == "Could not finish")
        );
        assert_eq!(translator.child_ended("a").len(), 0);
    }
}

#[test]
fn compaction_refreshes_the_next_answer_without_a_token_reading() {
    let mut run = replay("real-session");
    let boundary = run
        .events
        .iter()
        .find_map(|event| match event {
            Event::System(message) => message.compaction(),
            _ => None,
        })
        .expect("compaction boundary");
    assert_eq!(boundary.after, Some(31949));
    run.translator.notification(
        "item/completed",
        &json!({"item":{"itemId":"after-compact", "kind":"agentMessage", "text":"next"}}),
    );
    let events = run
        .translator
        .notification("session/statusChanged", &json!({}));
    assert!(
        matches!(&events[0], Event::Assistant(message) if message.message.extra["usage"]["input_tokens"] == 31949)
    );
    assert!(
        run.results()
            .iter()
            .all(|result| !result.extra.contains_key("usage"))
    );
}

#[test]
fn unavailable_children_end_independently_and_preserve_known_summaries() {
    let mut translator = with_child();
    translator.child_item(
        "a",
        &json!({"itemId":"answer-a", "kind":"agentMessage", "text":"Partial work"}),
    );
    for id in ["b", "c"] {
        translator.notification("item/completed", &json!({"item":{"itemId":format!("spawn-{id}"), "kind":"toolCall", "tool":"subagent_spawn", "args":"{}", "visibleOutput":format!(r#"{{"subagent_id":"{id}"}}"#)}}));
        translator.notification("item/updated", &json!({"item":{"itemId":format!("task-{id}"), "kind":"subagent", "subagentId":id, "childSessionId":format!("session-{id}"), "controlStatus":"resultReady"}}));
    }
    let first = translator.child_unavailable("a");
    assert!(
        matches!(&first[0], Event::Background(Background::Ended(task)) if task.summary == "Partial work" && task.outcome == BackgroundOutcome::Failed)
    );
    for id in ["b", "c"] {
        assert_eq!(
            outcomes(&translator.child_unavailable(id)),
            [BackgroundOutcome::Failed]
        );
        assert_eq!(translator.child_unavailable(id).len(), 0);
    }
}

#[test]
fn manual_operations_preserve_the_model_turn_and_omit_its_answer() {
    let mut translator = translator("s");
    translator.set_previous_turn(Some("previous".into()));
    translator.notification("turn/started", &json!({"turnId":"running"}));
    translator.notification(
        "item/completed",
        &json!({"item":{"itemId":"answer", "kind":"agentMessage", "text":"Prior answer"}}),
    );
    let events = translator.manual_ended(Some(("/compact", true)), true, None);
    assert!(matches!(&events[0], Event::Assistant(_)));
    assert!(
        matches!(&events[1], Event::User(user) if user.was_kept() && user.branch_point() == Some("previous"))
    );
    assert!(matches!(&events[2], Event::Result(result) if result.result.is_none()));
    assert_eq!(translator.turn_id(), Some("running"));
    assert_eq!(translator.previous_turn.as_deref(), Some("previous"));
    let refused = translator.manual_ended(Some(("/compact", false)), false, Some("refused".into()));
    assert!(matches!(&refused[0], Event::User(user) if !user.was_kept()));
    assert_eq!(translator.turn_id(), Some("running"));
    translator.interrupt_sent();
    translator.interrupt_refused();
    let cancelled = translator.notification(
        "turn/completed",
        &json!({"turnId":"running", "terminal":"cancelled"}),
    );
    assert!(cancelled.iter().any(|event| matches!(event, Event::Failure(failure) if failure.kind == FailureKind::Cancelled { by_hook: false })));
}

#[test]
fn a_compaction_without_after_tokens_clears_the_previous_usage() {
    let mut run = replay("real-session");
    run.translator.notification("item/completed", &json!({"item":{"itemId":"unknown-compact","kind":"compaction","trigger":"automatic","outcome":"compacted"}}));
    run.translator.notification(
        "item/completed",
        &json!({"item":{"itemId":"unknown-after","kind":"agentMessage","text":"next"}}),
    );
    let events = run
        .translator
        .notification("session/statusChanged", &json!({}));
    assert!(
        matches!(&events[0],Event::Assistant(message) if !message.message.extra.contains_key("usage"))
    );
}
