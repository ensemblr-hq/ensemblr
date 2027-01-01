//! Replays every recorded fixture through the [`Translator`].

use std::collections::HashSet;
use std::path::PathBuf;

use ensemblr_harness::{
    Background, BackgroundOutcome, CompactionPhase, ContentBlock, Event, FailureKind, GoalStatus,
    PermissionDecision, TurnResult,
};
use serde_json::{Value, json};

use super::Translator;

/// What replaying one fixture produced.
struct Replayed {
    events: Vec<Event>,
    translator: Translator,
    /// The request that answered the recorded question, if one was asked.
    answer: Option<(&'static str, Value)>,
}

/// A translator for the session `id` in the fixtures' worktree.
fn translator(id: &str) -> Translator {
    Translator::new(
        id.to_owned(),
        PathBuf::from("/work/notes-app"),
        "muse-spark-1.3".to_owned(),
    )
}

/// Feeds the recording `name` to a translator the way the session would.
fn replay(name: &str) -> Replayed {
    let path = format!("{}/tests/fixtures/{name}.jsonl", env!("CARGO_MANIFEST_DIR"));
    let recording =
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let mut events = Vec::new();
    let mut current: Option<Translator> = None;
    let mut answer = None;
    let mut early = Vec::new();
    for line in recording.lines() {
        let line: Value = serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}"));
        let message = &line["msg"];
        let params = &message["params"];
        let method = message["method"].as_str();
        if line["dir"] == "client" {
            match (method, current.as_mut()) {
                (Some("turn/start" | "turn/steer"), Some(translator)) => translator.turn_sent(
                    params["commandId"].as_str().unwrap_or_default().to_owned(),
                    params["input"][0]["text"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                ),
                (Some("turn/start" | "turn/steer"), None) => early.push(params.clone()),
                (Some("turn/interrupt"), Some(translator)) => translator.interrupt_sent(),
                _ => {}
            }
            continue;
        }
        let result = &message["result"];
        if let Some(id) = result["session"]["sessionId"].as_str() {
            let forked = result["session"]["forkedFrom"].is_object();
            if current.is_none() || forked {
                let mut next = translator(id);
                if forked {
                    next.set_previous_turn(current.as_ref().and_then(|t| t.previous_turn.clone()));
                }
                current = Some(next);
            }
        }
        let Some(translator) = current.as_mut() else {
            continue;
        };
        if result.get("usage").is_some() {
            events.extend(translator.usage(result));
        }
        if let (Some(method), true) = (method, method != Some("hook/request")) {
            events.extend(translator.notification(method, params));
            if method == "userInput/requested" {
                let id = ensemblr_harness::PermissionRequestId::new(
                    params["userInputId"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                );
                answer = translator.answer(
                    &id,
                    &PermissionDecision::Allow {
                        updated_input: Some(json!({"answers": {"Which colour?": "Blue"}})),
                    },
                );
            }
        }
    }
    assert!(
        early.is_empty(),
        "{name}: a turn was sent before the session"
    );
    Replayed {
        events,
        translator: current.unwrap_or_else(|| panic!("{name}: no session")),
        answer,
    }
}

impl Replayed {
    /// The turn results, in order.
    fn results(&self) -> Vec<&TurnResult> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::Result(result) => Some(result),
                _ => None,
            })
            .collect()
    }

    /// Every finished answer text, leaving out the user's replayed messages.
    fn texts(&self) -> Vec<&str> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::Assistant(message) => Some(&message.message.content),
                _ => None,
            })
            .flatten()
            .filter_map(|block| match block {
                ContentBlock::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// The content blocks of the assistant and user messages.
    fn blocks(&self) -> impl Iterator<Item = &ContentBlock> {
        self.events.iter().flat_map(|event| match event {
            Event::Assistant(message) => message.message.content.as_slice(),
            Event::User(message) => message.message.content.as_slice(),
            _ => &[],
        })
    }

    /// The names of the tools called, in order.
    fn tools(&self) -> Vec<&str> {
        self.blocks()
            .filter_map(|block| match block {
                ContentBlock::ToolUse { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Each tool result's text and whether it failed.
    fn outputs(&self) -> Vec<(&str, bool)> {
        self.blocks()
            .filter_map(|block| match block {
                ContentBlock::ToolResult {
                    content, is_error, ..
                } => Some((content.as_str().unwrap_or_default(), *is_error)),
                _ => None,
            })
            .collect()
    }

    /// The texts replayed as the user's own.
    fn replays(&self) -> Vec<&str> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::User(user) if user.is_replay() => match user.message.content.first() {
                    Some(ContentBlock::Text { text, .. }) => Some(text.as_str()),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    /// The kinds of failure reported.
    fn failures(&self) -> Vec<FailureKind> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::Failure(failure) => Some(failure.kind),
                _ => None,
            })
            .collect()
    }

    /// Checks what holds for every recording: `turns` results, no call
    /// announced or answered twice, and no unknown message.
    fn check(&self, name: &str, turns: usize) {
        assert_eq!(self.results().len(), turns, "{name}: results");
        let mut uses = HashSet::new();
        let mut answers = HashSet::new();
        for block in self.blocks() {
            match block {
                ContentBlock::ToolUse { id, .. } => assert!(uses.insert(id), "{name}: {id} twice"),
                ContentBlock::ToolResult { tool_use_id, .. } => {
                    assert!(uses.contains(tool_use_id), "{name}: orphan result");
                    assert!(answers.insert(tool_use_id), "{name}: two results");
                }
                _ => {}
            }
        }
        assert_eq!(uses.len(), answers.len(), "{name}: unanswered calls");
        let unknown = self
            .events
            .iter()
            .filter(|event| matches!(event, Event::Unknown(_)))
            .count();
        assert_eq!(unknown, 0, "{name}: unknown events");
    }
}

const ANSWER: &str = "The notes have two lines.";

#[test]
fn a_lost_login_fails_the_turn_once_as_not_signed_in() {
    let run = replay("401");
    run.check("401", 1);
    assert_eq!(run.failures(), [FailureKind::NotSignedIn]);
    assert!(run.results()[0].is_error);
    assert_eq!(run.results()[0].duration_ms, 622);
    assert_eq!(run.replays(), ["SCRIPTED hi"]);
}

#[test]
fn a_used_up_plan_fails_as_billing_and_keeps_muses_words() {
    let run = replay("402");
    run.check("402", 1);
    assert_eq!(run.failures(), [FailureKind::Billing]);
    assert_eq!(
        run.results()[0].errors,
        ["API error 402: You have reached your usage limit (insufficient_quota)"]
    );
}

#[test]
fn a_rate_limited_turn_reports_each_retry_and_completes() {
    for (name, status) in [("429", 429), ("529", 529)] {
        let run = replay(name);
        run.check(name, 1);
        let retries: Vec<_> = run
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Retry(retry) => Some(retry),
                _ => None,
            })
            .collect();
        assert_eq!(retries.len(), 6, "{name}");
        assert_eq!(retries[0].attempt, Some(1), "{name}");
        assert_eq!(retries[0].max_attempts, Some(10), "{name}");
        assert_eq!(retries[0].http_status, Some(status), "{name}");
        assert_eq!(run.texts(), [ANSWER], "{name}");
        assert!(!run.results()[0].is_error, "{name}");
    }
}

#[test]
fn a_backgrounded_command_starts_once_and_ends_once_as_stopped() {
    let run = replay("background");
    run.check("background", 1);
    let started: Vec<_> = run
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Background(Background::Started(task)) => Some(task),
            _ => None,
        })
        .collect();
    let ended: Vec<_> = run
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Background(Background::Ended(task)) => Some(task),
            _ => None,
        })
        .collect();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].kind, "local_bash");
    assert!(started[0].description.starts_with("for i in 1 2 3;"));
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].id, started[0].id);
    assert_eq!(ended[0].outcome, BackgroundOutcome::Stopped);
    assert_eq!(ended[0].summary, "cancelled by runtime client");
    let printed = ended[0].output.as_ref().unwrap();
    assert_eq!(printed.text, "line 1\nline 2\nline 3");
    assert!(!printed.truncated);
    assert_eq!(run.tools(), ["Bash", "Bash"]);
}

#[test]
fn compaction_is_announced_and_answers_carry_usage_and_window() {
    let run = replay("compaction");
    run.check("compaction", 4);
    let phases: Vec<_> = run
        .events
        .iter()
        .filter(|event| matches!(event, Event::Compaction(_)))
        .collect();
    assert_eq!(phases, [&Event::Compaction(CompactionPhase::Started)]);
    assert_eq!(run.texts(), [ANSWER; 4]);
    let first = run.events.iter().find_map(|event| match event {
        Event::Assistant(message) => Some(message),
        _ => None,
    });
    let first = first.map(|message| (&message.message.extra["usage"], message.context_window()));
    assert_eq!(
        first,
        Some((&json!({"input_tokens": 120_000}), Some(200_000)))
    );
}

#[test]
fn edits_arrive_as_read_edit_and_write_with_absolute_paths() {
    let run = replay("edit");
    run.check("edit", 1);
    assert_eq!(run.tools(), ["Read", "Edit", "Write"]);
    let inputs: Vec<_> = run
        .blocks()
        .filter_map(|block| match block {
            ContentBlock::ToolUse { input, .. } => Some(input.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        inputs[1],
        json!({
            "file_path": "/work/notes-app/notes.txt",
            "old_string": "alpha",
            "new_string": "gamma",
        })
    );
    assert!(run.outputs()[1].0.contains("-alpha\n+gamma\n"));
}

#[test]
fn a_forked_session_replays_with_the_source_turn_as_its_branch_point() {
    let run = replay("fork");
    run.check("fork", 3);
    assert_eq!(
        run.replays(),
        ["SCRIPTED one", "SCRIPTED two", "SCRIPTED three"]
    );
    let points: Vec<bool> = run
        .events
        .iter()
        .filter_map(|event| match event {
            Event::User(user) if user.is_replay() => Some(user.branch_point().is_some()),
            _ => None,
        })
        .collect();
    assert_eq!(points, [false, true, true]);
}

#[test]
fn a_goal_is_followed_and_its_own_turns_are_not_replayed() {
    let run = replay("goal");
    run.check("goal", 2);
    assert_eq!(run.replays(), [""; 0]);
    let goals: Vec<_> = run
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Goal(goal) => Some(
                goal.as_ref()
                    .map(|goal| (goal.objective.as_str(), goal.status.clone())),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(
        goals,
        [
            Some(("Tidy the notes", GoalStatus::Active)),
            Some(("Tidy the notes", GoalStatus::Paused)),
            None,
        ]
    );
}

#[test]
fn an_interrupt_we_asked_for_is_no_failure() {
    let run = replay("interrupt");
    run.check("interrupt", 2);
    assert_eq!(run.failures(), [] as [FailureKind; 0]);
    assert!(run.results()[0].is_error);
    assert!(!run.results()[1].is_error);
    assert_eq!(run.replays(), ["SCRIPTED wait", "SCRIPTED go on"]);
    assert!(run.outputs()[0].1);
}

#[test]
fn mcp_tools_keep_their_names() {
    let run = replay("mcp");
    run.check("mcp", 1);
    assert_eq!(run.tools(), ["mcp__ens__ping", "mcp__ens__shot"]);
    assert_eq!(run.outputs()[0], ("pong", false));
}

#[test]
fn a_session_without_turns_says_nothing_of_them() {
    let run = replay("models-mcp");
    run.check("models-mcp", 0);
    assert_eq!(run.events, [] as [Event; 0]);
}

#[test]
fn a_reasoning_summary_is_a_thought_before_the_answer() {
    let run = replay("plain-thinking");
    run.check("plain-thinking", 1);
    let thought = run.blocks().find_map(|block| match block {
        ContentBlock::Thinking { thinking, .. } => Some(thinking.as_str()),
        _ => None,
    });
    assert_eq!(
        thought,
        Some("**Reading the notes**\n\nThe file has two lines, so one read is enough.")
    );
    assert_eq!(run.results()[0].result.as_deref(), Some(ANSWER));
}

#[test]
fn a_question_is_asked_once_and_answered_by_label() {
    let run = replay("question");
    run.check("question", 1);
    let asked: Vec<_> = run
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Question(request) => Some(request),
            _ => None,
        })
        .collect();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].questions[0].question, "Which colour?");
    assert_eq!(asked[0].questions[0].options[1].label, "Blue");
    let (method, params) = run.answer.clone().unwrap_or_else(|| panic!("no answer"));
    assert_eq!(method, "userInput/answer");
    assert_eq!(
        params["answers"],
        json!([{"questionId": "q1", "selectedLabel": "Blue"}])
    );
    assert_eq!(run.tools(), ["AskUserQuestion"]);
}

#[test]
fn a_real_session_reports_both_windows_and_its_compaction() {
    let run = replay("real-session");
    run.check("real-session", 2);
    let windows: Vec<_> = run
        .events
        .iter()
        .filter_map(|event| match event {
            Event::RateLimit(limit) => Some((
                limit.window.as_deref(),
                limit.status.as_str(),
                limit.resets_at,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(windows.len(), 8);
    assert!(windows.contains(&(Some("five_hour"), "allowed", Some(1_798_748_545_000))));
    assert!(windows.contains(&(Some("seven_day"), "allowed", Some(1_799_020_800_000))));
    assert!(run.events.iter().any(|event| matches!(
        event,
        Event::System(message) if message.subtype == "compact_boundary"
    )));
    assert_eq!(run.tools(), ["Read", "Bash"]);
    assert_eq!(run.texts().last(), Some(&"2"));
}

#[test]
fn a_resumed_session_answers_each_turn_once() {
    let run = replay("resume");
    run.check("resume", 2);
    assert_eq!(run.replays(), ["SCRIPTED one", "SCRIPTED two"]);
    assert_eq!(run.texts(), [ANSWER; 2]);
}

#[test]
fn a_shell_command_reads_as_bash_with_its_output() {
    let run = replay("shell-allowed");
    run.check("shell-allowed", 1);
    assert_eq!(run.tools(), ["Bash"]);
    assert_eq!(run.outputs(), [("alpha\nbeta\n", false)]);
}

#[test]
fn a_refused_call_has_an_error_result_with_the_reason() {
    let run = replay("shell-denied");
    run.check("shell-denied", 1);
    assert_eq!(run.outputs(), [("The user refused this call.", true)]);
}

#[test]
fn a_steered_message_is_replayed_inside_its_turn() {
    let run = replay("steer");
    run.check("steer", 1);
    assert_eq!(run.replays(), ["SCRIPTED wait", "Use blue instead."]);
}

#[test]
fn a_subagent_starts_once_and_ends_once_after_its_last_read() {
    let mut run = replay("subagent");
    run.check("subagent", 1);
    let children = run.translator.children();
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].subagent_id, "subagent-1");
    assert!(children[0].result_ready);
    let item = json!({"itemId": "child-1", "kind": "agentMessage", "text": "Done."});
    assert_eq!(run.translator.child_item("subagent-1", &item).len(), 1);
    assert_eq!(run.translator.child_item("subagent-1", &item).len(), 0);
    let ended = run.translator.child_ended("subagent-1");
    assert!(matches!(
        ended.as_slice(),
        [Event::Background(Background::Ended(task))]
            if task.outcome == BackgroundOutcome::Completed
    ));
    assert_eq!(run.translator.child_ended("subagent-1").len(), 0);
    assert_eq!(run.translator.children().len(), 0);
    let starts = run
        .events
        .iter()
        .filter(|event| matches!(event, Event::Background(Background::Started(_))))
        .count();
    assert_eq!(starts, 1);
    assert_eq!(run.tools(), ["Agent", "Bash"]);
}

#[test]
fn a_process_that_dies_mid_turn_gets_one_result_and_no_open_call() {
    let mut translator = translator("s");
    translator.turn_sent("c1".to_owned(), "go".to_owned());
    translator.notification("turn/started", &json!({"turnId": "t1", "commandId": "c1"}));
    translator.notification(
        "item/started",
        &json!({"item": {"itemId": "i1", "kind": "toolCall", "tool": "bash", "args": "{}"}}),
    );
    let run = Replayed {
        events: translator.exited("Muse Code exited"),
        translator,
        answer: None,
    };
    assert_eq!(run.failures(), [FailureKind::Disconnected]);
    assert_eq!(run.results().len(), 1);
    assert_eq!(run.replays(), ["go"]);
    assert_eq!(run.outputs(), [("Muse Code exited", true)]);
}

#[test]
fn an_unknown_notification_is_kept_as_it_arrived() {
    let params = json!({"sessionId": "s", "n": 1});
    assert_eq!(
        translator("s").notification("future/thing", &params),
        [Event::Unknown(
            json!({"method": "future/thing", "params": params})
        )]
    );
}

/// A translator whose `subagent_spawn` call made the child `a`, published as
/// the task `task-a`.
fn with_child() -> Translator {
    let mut translator = translator("s");
    translator.notification(
        "item/completed",
        &json!({"item": {
            "itemId": "spawn-a", "kind": "toolCall", "tool": "subagent_spawn",
            "args": "{}", "visibleOutput": r#"{"subagent_id":"a"}"#,
        }}),
    );
    child_update(&mut translator, &json!({"childSessionId": "c"}));
    translator
}

/// Updates the child `a`'s item with `fields`, returning the events.
fn child_update(translator: &mut Translator, fields: &Value) -> Vec<Event> {
    let mut item = json!({
        "itemId": "task-a", "kind": "subagent", "subagentId": "a",
        "status": "inProgress", "controlStatus": "running",
    });
    for (key, value) in fields.as_object().into_iter().flatten() {
        item[key] = value.clone();
    }
    translator.notification("item/updated", &json!({"item": item}))
}

/// The outcomes of the background tasks `events` end.
fn outcomes(events: &[Event]) -> Vec<BackgroundOutcome> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Background(Background::Ended(task)) => Some(task.outcome.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_terminal_child_waits_for_its_last_read_and_keeps_its_status() {
    for (status, expected) in [
        ("failed", BackgroundOutcome::Failed),
        ("cancelled", BackgroundOutcome::Stopped),
        ("timedOut", BackgroundOutcome::Other("timedOut".to_owned())),
    ] {
        let mut translator = with_child();
        let events = child_update(&mut translator, &json!({"status": status}));
        assert_eq!(outcomes(&events), [] as [BackgroundOutcome; 0], "{status}");
        assert!(translator.children()[0].result_ready, "{status}");
        assert_eq!(
            outcomes(&translator.child_ended("a")),
            [expected],
            "{status}"
        );
    }
}

#[test]
fn a_terminal_child_with_no_session_to_read_ends_at_once() {
    let mut translator = translator("s");
    let events = child_update(&mut translator, &json!({"status": "failed"}));
    assert_eq!(events.len(), 0);
    assert_eq!(translator.children().len(), 0);
}

#[test]
fn a_stopped_child_reads_as_stopped() {
    let result = json!({"item": {
        "itemId": "result-a", "kind": "subagentResult", "subagentId": "a",
        "status": "completed", "resultStatus": "cancelled",
    }});
    let mut by_result = with_child();
    by_result.notification("item/completed", &result);
    assert_eq!(
        outcomes(&by_result.child_ended("a")),
        [BackgroundOutcome::Stopped]
    );
    let mut by_owner = with_child();
    child_update(&mut by_owner, &json!({"ownerStopped": true}));
    assert_eq!(
        outcomes(&by_owner.child_ended("a")),
        [BackgroundOutcome::Stopped]
    );
}

#[test]
fn a_process_that_dies_keeps_a_finished_childs_outcome() {
    let mut translator = with_child();
    child_update(&mut translator, &json!({"status": "failed"}));
    assert_eq!(
        outcomes(&translator.exited("Muse Code exited")),
        [BackgroundOutcome::Failed]
    );
}

#[test]
fn a_published_task_id_names_its_subagent() {
    let translator = with_child();
    assert_eq!(translator.subagent_id("task-a"), Some("a"));
    assert_eq!(translator.subagent_id("a"), None);
}

/// A translator holding one "pick several" card, `q`, under the id `u`.
fn with_question() -> Translator {
    let mut translator = translator("s");
    translator.notification(
        "userInput/requested",
        &json!({"sessionId": "s", "userInputId": "u", "itemId": "i", "questions": [{
            "id": "q1", "question": "q", "header": "h",
            "selection": {"mode": "multiple"},
            "options": [{"label": "Red, dark"}, {"label": "Blue"}],
        }]}),
    );
    translator
}

/// The answers `translator` builds for card `u` when the user's reply reads
/// `text`, with the note "note".
fn answered(translator: &mut Translator, text: &str) -> Option<Value> {
    let decision = PermissionDecision::Allow {
        updated_input: Some(json!({
            "answers": {"q": text},
            "annotations": {"q": {"notes": "note"}},
        })),
    };
    let id = ensemblr_harness::PermissionRequestId::new("u".to_owned());
    let (_, params) = translator.answer(&id, &decision)?;
    Some(params["answers"].clone())
}

#[test]
fn own_text_beside_picked_labels_goes_in_the_note() {
    assert_eq!(
        answered(&mut with_question(), "Red, dark, Blue, and teal, too"),
        Some(json!([{
            "questionId": "q1",
            "selectedLabels": ["Red, dark", "Blue"],
            "note": "and teal, too\nnote",
        }]))
    );
    assert_eq!(
        answered(&mut with_question(), "Bluegreen"),
        Some(json!([{"questionId": "q1", "freeText": "Bluegreen", "note": "note"}]))
    );
}

#[test]
fn a_question_stays_answerable_until_its_answer_is_acknowledged() {
    let mut translator = with_question();
    assert!(answered(&mut translator, "Blue").is_some());
    assert!(answered(&mut translator, "Blue").is_some());
    translator.acknowledge_answer(&ensemblr_harness::PermissionRequestId::new("u".to_owned()));
    assert_eq!(answered(&mut translator, "Blue"), None);
}

#[test]
fn settling_withdraws_the_card_only_when_our_answer_did_not_settle_it() {
    let settled = json!({"sessionId": "s", "userInputId": "u", "outcome": "answered"});
    let mut ours = with_question();
    answered(&mut ours, "Blue");
    assert_eq!(ours.notification("userInput/settled", &settled), []);
    let mut theirs = with_question();
    assert!(matches!(
        theirs
            .notification("userInput/settled", &settled)
            .as_slice(),
        [Event::PermissionCancelled(_)]
    ));
}

mod regressions;
