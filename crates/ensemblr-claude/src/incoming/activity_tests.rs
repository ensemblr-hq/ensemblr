//! Activity frames defined by the Claude Code Agent SDK.

use ensemblr_harness::{Background, BackgroundEnded, Event};
use serde_json::json;

use super::{Incoming, Runs, parse_current, parse_line};

/// Progress and live updates retain their reported task details.
#[test]
fn background_progress_and_updates_reach_the_session() {
    assert_eq!(
        parse_line(r#"{"type":"system","subtype":"task_progress","task_id":"a","usage":{"total_tokens":12,"tool_uses":3,"duration_ms":45},"last_tool_name":"Read","summary":"Reading"}"#).unwrap(),
        Incoming::event(Event::Background(Background::Progress {
            id: "a".into(),
            run_id: None,
            usage: Some(ensemblr_harness::TaskUsage { tokens: 12, tool_uses: 3, duration_ms: 45 }),
            last_tool: Some("Read".into()),
            summary: Some("Reading".into()),
        })),
    );
    assert_eq!(
        parse_line(r#"{"type":"system","subtype":"task_updated","task_id":"a","patch":{"status":"paused","error":"Waiting"}}"#).unwrap(),
        Incoming::event(Event::Background(Background::Updated {
            id: "a".into(),
            run_id: None,
            status: Some(ensemblr_harness::BackgroundStatus::Paused),
            is_backgrounded: None,
            error: Some("Waiting".into()),
        })),
    );
}

/// A move to the background does not require a status in the same patch.
#[test]
fn background_move_without_a_status_is_kept() {
    assert_eq!(
        parse_line(r#"{"type":"system","subtype":"task_updated","task_id":"a","patch":{"is_backgrounded":true}}"#).unwrap(),
        Incoming::event(Event::Background(Background::Updated {
            id: "a".into(),
            run_id: None,
            status: None,
            is_backgrounded: Some(true),
            error: None,
        })),
    );
}

/// A patch without a live status can still announce a replacement run.
#[test]
fn a_run_id_survives_a_patch_without_a_membership_change() {
    assert_eq!(
        parse_line(r#"{"type":"system","subtype":"task_updated","task_id":"a","run_id":"2","patch":{"status":"completed"}}"#).unwrap(),
        Incoming::event(Event::Background(Background::Updated {
            id: "a".into(),
            run_id: Some("2".into()),
            status: None,
            is_backgrounded: None,
            error: None,
        })),
    );
}

/// Each wire kind gets its own activity kind and shell-like tasks expose output.
#[test]
fn background_snapshots_map_task_kinds_and_omit_ambient_work() {
    use ensemblr_harness::BackgroundKind;
    let tasks = [
        ("local_agent", BackgroundKind::Subagent, false),
        ("local_bash", BackgroundKind::Shell, true),
        ("monitor", BackgroundKind::Monitor, true),
        ("monitor_mcp", BackgroundKind::Monitor, true),
        ("monitor_ws", BackgroundKind::Monitor, true),
        ("local_workflow", BackgroundKind::Workflow, false),
        ("mcp_task", BackgroundKind::McpTask, false),
        ("future", BackgroundKind::Other("future".into()), false),
    ];
    let wire_tasks: Vec<_> = tasks
        .iter()
        .map(|(kind, _, _)| {
            json!({
                "task_id": kind, "task_type": kind, "description": "Work"
            })
        })
        .chain([json!({
            "task_id": "watcher", "task_type": "monitor", "description": "Watcher", "ambient": true
        })])
        .collect();
    let line = json!({"type":"system","subtype":"background_tasks_changed","tasks":wire_tasks});
    let Incoming::Event(event) = parse_line(&line.to_string()).unwrap() else {
        panic!("expected a harness event");
    };
    let Event::Background(Background::Snapshot(snapshot)) = *event else {
        panic!("expected a background snapshot");
    };
    assert_eq!(snapshot.len(), tasks.len());
    for (task, (id, kind, output)) in snapshot.iter().zip(tasks) {
        assert_eq!(task.id, id);
        assert_eq!(task.kind, kind);
        assert_eq!(task.has_output, output);
        assert!(task.can_stop);
    }
}

/// A goal message carries its latest progress, or clears it on explicit null.
#[test]
fn active_goal_frames_confirm_and_clear_the_goal() {
    use ensemblr_harness::{Goal, GoalStatus};
    assert_eq!(
        parse_line(r#"{"type":"active_goal","value":{"condition":"Ship","iterations":2,"set_at":1,"tokens_at_start":123,"last_reason":"Still testing"}}"#).unwrap(),
        Incoming::event(Event::Goal(Some(Goal {
            objective: "Ship".into(),
            status: GoalStatus::Active,
            iterations: Some(2),
            last_reason: Some("Still testing".into()),
            tokens_used: None,
            token_budget: None,
            elapsed_secs: None,
        }))),
    );
    assert_eq!(
        parse_line(r#"{"type":"active_goal","value":null}"#).unwrap(),
        Incoming::event(Event::Goal(None)),
    );
    assert!(matches!(
        parse_line(r#"{"type":"active_goal"}"#).unwrap(),
        Incoming::Event(event) if matches!(*event, Event::Unknown(_))
    ));
}

/// A delayed finish or snapshot from an older run cannot remove its replacement.
#[test]
fn a_delayed_frame_does_not_end_the_new_run() {
    use super::{Runs, parse_current};
    let mut runs = Runs::default();
    let current = r#"{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_id":"a","run_id":"002","task_type":"local_agent","description":"Current"}]}"#;
    let stale_snapshot = current.replace("002", "001");
    let stale_end = r#"{"type":"system","subtype":"task_notification","task_id":"a","run_id":"001","tool_use_id":"call","status":"completed"}"#;
    assert!(parse_current(current, &mut runs).unwrap().is_some());
    assert!(parse_current(&stale_snapshot, &mut runs).unwrap().is_none());
    assert!(parse_current(stale_end, &mut runs).unwrap().is_none());
    assert!(
        parse_current(&stale_end.replace("001", "002"), &mut runs)
            .unwrap()
            .is_some()
    );
}

/// An end sentence is reduced to what it adds to the outcome and the name, and
/// its exit code is kept apart. Anything else stays as Claude Code wrote it.
#[test]
fn an_end_sentence_keeps_only_what_it_adds() {
    for (summary, exit_code, adds) in [
        (
            r#"Background command "Run the suite" completed (exit code 0)"#,
            Some(0),
            "",
        ),
        (
            r#"Background command "Run the suite" failed with exit code 101"#,
            Some(101),
            "",
        ),
        (r#"Background command "Watch" was stopped"#, None, ""),
        (
            r#"Background command "grep "a b" failed.log" completed (exit code 1)"#,
            Some(1),
            "",
        ),
        (
            r#"Background command "Serve" ended (exit code unknown: check its output)"#,
            None,
            "ended (exit code unknown: check its output)",
        ),
        (r#"Monitor "Build log" stream ended"#, None, "stream ended"),
        (
            r#"Monitor "Build log" script failed (exit 2)"#,
            Some(2),
            "script failed",
        ),
        ("Sleep 30 seconds", None, "Sleep 30 seconds"),
    ] {
        let end = end_of(&["local_bash"], summary);
        assert_eq!((end.exit_code, end.summary.as_str()), (exit_code, adds));
    }
}

#[test]
fn a_subagents_answer_is_never_taken_for_an_end_sentence() {
    for answer in [
        r#"Background command "Build" completed (exit code 0)"#,
        r#"Monitor "API latency" failed twice overnight; the pager was off."#,
    ] {
        for kinds in [&["local_agent"][..], &["local_bash", "local_agent"]] {
            let end = end_of(kinds, answer);
            assert_eq!((end.exit_code, end.summary.as_str()), (None, answer));
        }
    }
}

/// The end, with `summary`, of a task that started as each of the wire types
/// `task_types` in turn, as a Session's stream reads it.
fn end_of(task_types: &[&str], summary: &str) -> BackgroundEnded {
    let mut runs = Runs::default();
    for task_type in task_types {
        let started = json!({
            "type": "system",
            "subtype": "task_started",
            "task_id": "a",
            "task_type": task_type,
            "description": "Work",
        });
        parse_current(&started.to_string(), &mut runs).unwrap();
    }
    let ended = json!({
        "type": "system",
        "subtype": "task_notification",
        "task_id": "a",
        "status": "completed",
        "summary": summary,
    });
    let Some(Incoming::Event(event)) = parse_current(&ended.to_string(), &mut runs).unwrap() else {
        panic!("{summary}: not an event");
    };
    let Event::Background(Background::Ended(end)) = *event else {
        panic!("{summary}: not an end");
    };
    end
}
