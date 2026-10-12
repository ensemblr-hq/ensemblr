//! How events read and write as JSON, and what old or newer records read as.

use concierge_core::{
    Access, AccessLevel, ApprovalMode, AutomationId, ClaudeSessionId, Folder, Grant, ProjectId,
    Task, TaskId,
};
use uuid::Uuid;

use super::{StoredEvent, from_json, to_json};
use crate::event::{AutomationEvent, Event, NoticeRemedy, TaskActivity, TaskEvent};

fn task() -> Task {
    let access = Access::new(AccessLevel::FullAccess)
        .with_grant(Grant::ComputerUse)
        .unwrap();
    Task::new(
        TaskId::from_uuid(Uuid::from_u128(1)),
        ClaudeSessionId::from_uuid(Uuid::from_u128(2)),
        access,
        ApprovalMode::Auto,
    )
    .with_folder(Folder::new("/home/me/notes").unwrap())
}

fn round_trip(event: &Event) -> Option<Event> {
    let json = to_json(&StoredEvent::from_event(event)).unwrap();
    from_json::<StoredEvent>(&json).unwrap().to_event().unwrap()
}

#[test]
fn an_event_survives_a_round_trip_through_json() {
    let event = Event::Task(TaskEvent::Created(task()));

    assert_eq!(round_trip(&event), Some(event));
}

#[test]
fn a_notice_survives_a_round_trip_through_json() {
    for remedy in [
        None,
        Some(NoticeRemedy::NetworkSettings {
            refused: vec!["mcp.linear.app".to_owned()],
        }),
    ] {
        let event = Event::Activity(TaskActivity::Notice {
            task: TaskId::from_uuid(Uuid::from_u128(1)),
            text: "MCP server ledger did not start".to_owned(),
            remedy,
        });

        assert_eq!(round_trip(&event), Some(event));
    }
}

#[test]
fn a_notice_with_a_remedy_from_a_newer_concierge_keeps_its_text_without_one() {
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    let event = Event::Activity(TaskActivity::Notice {
        task,
        text: "MCP server ledger did not start".to_owned(),
        remedy: Some(NoticeRemedy::Connectors {
            connectors: vec!["ledger".to_owned()],
        }),
    });
    let json = to_json(&StoredEvent::from_event(&event)).unwrap();
    assert!(json.contains(r#""to":"connectors""#), "{json}");
    let newer = json.replace(r#""to":"connectors""#, r#""to":"somewhere_new""#);

    let read = from_json::<StoredEvent>(&newer)
        .unwrap()
        .to_event()
        .unwrap();

    assert_eq!(
        read,
        Some(Event::Activity(TaskActivity::Notice {
            task,
            text: "MCP server ledger did not start".to_owned(),
            remedy: None,
        }))
    );
}

#[test]
fn a_commands_output_survives_a_round_trip_through_json() {
    for command in [Some("mcp".to_owned()), None] {
        let event = Event::Activity(TaskActivity::CommandOutput {
            task: TaskId::from_uuid(Uuid::from_u128(1)),
            command,
            text: "| Server | Status |\n| --- | --- |\n| ledger | connected |".to_owned(),
        });

        assert_eq!(round_trip(&event), Some(event));
    }
}

#[test]
fn the_json_names_the_group_and_the_kind_of_event() {
    let event = Event::Task(TaskEvent::Archived {
        task: TaskId::from_uuid(Uuid::from_u128(1)),
    });

    let json = to_json(&StoredEvent::from_event(&event)).unwrap();

    assert_eq!(
        json,
        r#"{"group":"task","kind":"archived","task":"00000000-0000-0000-0000-000000000001"}"#
    );
}

#[test]
fn a_webhook_without_a_secret_is_corrupt() {
    let json = r#"{"group":"automation","kind":"saved","automation":{"id":"00000000-0000-0000-0000-000000000001","name":"A","prompt":"p","project":null,"folders":[],"access":{"level":"sandboxed","browser_control":false,"computer_use":false},"approval_mode":"ask","trigger":{"kind":"local_webhook"},"home_machine":"00000000-0000-0000-0000-000000000002"}}"#;
    let back: StoredEvent = from_json(json).unwrap();

    assert!(back.to_event().is_err());
}

#[test]
fn an_automation_saved_before_it_could_be_turned_off_reads_as_turned_on() {
    let json = r#"{"group":"automation","kind":"saved","automation":{"id":"00000000-0000-0000-0000-000000000001","name":"A","prompt":"p","project":null,"folders":[],"access":{"level":"sandboxed","browser_control":false,"computer_use":false},"approval_mode":"ask","trigger":{"kind":"terminal_command"},"home_machine":"00000000-0000-0000-0000-000000000002"}}"#;
    let back: StoredEvent = from_json(json).unwrap();

    let Some(Event::Automation(AutomationEvent::Saved(automation))) = back.to_event().unwrap()
    else {
        panic!("not a saved Automation");
    };
    assert!(automation.enabled());
    assert_eq!(automation.slug().as_str(), "a");
}

#[test]
fn an_automation_keeps_its_slug_and_a_bad_one_is_corrupt() {
    let saved = |slug: &str| {
        let json = format!(
            r#"{{"group":"automation","kind":"saved","automation":{{"id":"00000000-0000-0000-0000-000000000001","name":"Receipts","slug":"{slug}","prompt":"p","project":null,"folders":[],"access":{{"level":"sandboxed","browser_control":false,"computer_use":false}},"approval_mode":"ask","trigger":{{"kind":"terminal_command"}},"home_machine":"00000000-0000-0000-0000-000000000002"}}}}"#
        );
        from_json::<StoredEvent>(&json).unwrap().to_event()
    };

    let Some(Event::Automation(AutomationEvent::Saved(automation))) = saved("receipts-2").unwrap()
    else {
        panic!("not a saved Automation");
    };
    assert_eq!(automation.slug().as_str(), "receipts-2");
    assert!(saved("Receipts 2").is_err());
}

#[test]
fn placing_an_automation_survives_a_round_trip_through_json() {
    let event = Event::Automation(AutomationEvent::Placed {
        automation: AutomationId::from_uuid(Uuid::from_u128(1)),
        rank: -3,
    });

    assert_eq!(round_trip(&event), Some(event));
}

#[test]
fn a_run_outcome_from_a_newer_version_reads_as_unknown() {
    let json = r#"{"group":"automation","kind":"run_ended","run":"00000000-0000-0000-0000-000000000001","outcome":"timed_out"}"#;
    let back: StoredEvent = from_json(json).unwrap();

    assert_eq!(back.to_event().unwrap(), None);
}

#[test]
fn records_from_before_models_and_attachments_read_without_them() {
    let message: StoredEvent = from_json(
        r#"{"group":"activity","kind":"message","task":"00000000-0000-0000-0000-000000000001","author":"user","text":"hi"}"#,
    )
    .unwrap();
    let created: StoredEvent = from_json(
        r#"{"group":"task","kind":"created","task":{"id":"00000000-0000-0000-0000-000000000001","claude_session":"00000000-0000-0000-0000-000000000002","project":null,"folders":[],"access":{"level":"sandboxed","browser_control":false,"computer_use":false},"approval_mode":"ask"}}"#,
    )
    .unwrap();

    let Some(Event::Activity(TaskActivity::Message { attachments, .. })) =
        message.to_event().unwrap()
    else {
        panic!("not a message");
    };
    let Some(Event::Task(TaskEvent::Created(task))) = created.to_event().unwrap() else {
        panic!("not a task");
    };
    assert_eq!(attachments, Vec::<std::path::PathBuf>::new());
    assert_eq!(task.model(), None);
    assert_eq!(task.thinking_level(), None);
}

#[test]
fn a_message_keeps_what_it_mentions_and_one_from_before_mentions_reads_none() {
    let message = Event::Activity(TaskActivity::Message {
        task: TaskId::from_uuid(Uuid::from_u128(1)),
        author: crate::event::Author::User,
        text: "Read @notes.md".to_owned(),
        attachments: Vec::new(),
        mentions: vec!["/scratch/notes.md".into()],
        subagent: None,
    });
    let old: StoredEvent = from_json(
        r#"{"group":"activity","kind":"message","task":"00000000-0000-0000-0000-000000000001","author":"user","text":"Read @notes.md","attachments":["/scratch/attachments/a.pdf"]}"#,
    )
    .unwrap();

    assert_eq!(round_trip(&message), Some(message));
    let Some(Event::Activity(TaskActivity::Message { mentions, .. })) = old.to_event().unwrap()
    else {
        panic!("not a message");
    };
    assert_eq!(mentions, Vec::<std::path::PathBuf>::new());
}

#[test]
fn a_subagents_work_keeps_the_call_that_started_it_and_claudes_own_leaves_it_out() {
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    let subagent = Some("toolu_agent".to_owned());
    let events = [
        Event::Activity(TaskActivity::Message {
            task,
            author: crate::event::Author::Claude,
            text: "a.txt says alpha".to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            subagent: subagent.clone(),
        }),
        Event::Activity(TaskActivity::ToolCalled {
            task,
            call: "toolu_read".to_owned(),
            tool: "Read".to_owned(),
            input: r#"{"file_path":"/home/me/a.txt"}"#.to_owned(),
            subagent: subagent.clone(),
        }),
        Event::Activity(TaskActivity::ToolFinished {
            task,
            call: "toolu_read".to_owned(),
            output: "alpha".to_owned(),
            failed: false,
            refused: false,
            subagent,
        }),
    ];
    let own = Event::Activity(TaskActivity::ToolCalled {
        task,
        call: "toolu_agent".to_owned(),
        tool: "Agent".to_owned(),
        input: r#"{"description":"Read alpha"}"#.to_owned(),
        subagent: None,
    });

    for event in events {
        let json = to_json(&StoredEvent::from_event(&event)).unwrap();
        assert!(json.contains(r#""subagent":"toolu_agent""#), "{json}");
        assert_eq!(round_trip(&event), Some(event));
    }
    let json = to_json(&StoredEvent::from_event(&own)).unwrap();
    assert!(!json.contains("subagent"), "{json}");
    assert_eq!(round_trip(&own), Some(own));
}

#[test]
fn records_from_before_subagents_read_as_claudes_own() {
    let called: StoredEvent = from_json(
        r#"{"group":"activity","kind":"tool_called","task":"00000000-0000-0000-0000-000000000001","call":"c","tool":"Read","input":"{}"}"#,
    )
    .unwrap();

    let Some(Event::Activity(TaskActivity::ToolCalled { subagent, .. })) =
        called.to_event().unwrap()
    else {
        panic!("not a tool call");
    };
    assert_eq!(subagent, None);
}

#[test]
fn a_refused_call_survives_a_round_trip_and_one_from_before_refusals_reads_as_failed() {
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    let refused = Event::Activity(TaskActivity::ToolFinished {
        task,
        call: "toolu_write".to_owned(),
        output: "The user refused to let Claude use this tool.".to_owned(),
        failed: true,
        refused: true,
        subagent: None,
    });
    let old: StoredEvent = from_json(
        r#"{"group":"activity","kind":"tool_finished","task":"00000000-0000-0000-0000-000000000001","call":"c","output":"no","failed":true}"#,
    )
    .unwrap();

    assert_eq!(round_trip(&refused), Some(refused));
    let Some(Event::Activity(TaskActivity::ToolFinished {
        failed, refused, ..
    })) = old.to_event().unwrap()
    else {
        panic!("not a tool result");
    };
    assert!(failed);
    assert!(!refused);
}

#[test]
fn a_model_change_survives_a_round_trip_and_a_bad_one_is_corrupt() {
    let event = Event::Task(TaskEvent::ModelChanged {
        task: TaskId::from_uuid(Uuid::from_u128(1)),
        model: Some(concierge_core::Model::new("opus").unwrap()),
    });
    let bad: StoredEvent = from_json(
        r#"{"group":"task","kind":"model_changed","task":"00000000-0000-0000-0000-000000000001","model":"--bare"}"#,
    )
    .unwrap();

    assert_eq!(round_trip(&event), Some(event));
    assert!(bad.to_event().is_err());
}

#[test]
fn a_thinking_level_change_is_written_as_claude_codes_word_and_an_unknown_one_is_corrupt() {
    let event = Event::Task(TaskEvent::ThinkingLevelChanged {
        task: TaskId::from_uuid(Uuid::from_u128(1)),
        level: Some(concierge_core::ThinkingLevel::Xhigh),
    });
    let cleared = Event::Task(TaskEvent::ThinkingLevelChanged {
        task: TaskId::from_uuid(Uuid::from_u128(1)),
        level: None,
    });
    let unknown: StoredEvent = from_json(
        r#"{"group":"task","kind":"thinking_level_changed","task":"00000000-0000-0000-0000-000000000001","level":"ultra"}"#,
    )
    .unwrap();

    let written = serde_json::to_value(StoredEvent::from_event(&event)).unwrap();
    assert_eq!(written["kind"], "thinking_level_changed");
    assert_eq!(written["level"], "xhigh");
    assert_eq!(round_trip(&event), Some(event));
    assert_eq!(round_trip(&cleared), Some(cleared));
    assert!(unknown.to_event().is_err());
}

#[test]
fn a_task_created_with_a_model_and_a_thinking_level_keeps_both() {
    let task = task()
        .with_model(Some(concierge_core::Model::new("opus").unwrap()))
        .with_thinking_level(Some(concierge_core::ThinkingLevel::Low));
    let event = Event::Task(TaskEvent::Created(task));

    let written = serde_json::to_value(StoredEvent::from_event(&event)).unwrap();

    assert_eq!(written["task"]["thinking_level"], "low");
    assert_eq!(round_trip(&event), Some(event));
}

#[test]
fn pinning_and_moving_are_written_down_as_the_log_keeps_them() {
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    let project = ProjectId::from_uuid(Uuid::from_u128(2));
    let cases = [
        (
            TaskEvent::Pinned { task, rank: -7 },
            r#"{"group":"task","kind":"pinned","task":"00000000-0000-0000-0000-000000000001","rank":-7}"#,
        ),
        (
            TaskEvent::Unpinned { task },
            r#"{"group":"task","kind":"unpinned","task":"00000000-0000-0000-0000-000000000001"}"#,
        ),
        (
            TaskEvent::Moved {
                task,
                project: Some(project),
            },
            r#"{"group":"task","kind":"moved","task":"00000000-0000-0000-0000-000000000001","project":"00000000-0000-0000-0000-000000000002"}"#,
        ),
        (
            TaskEvent::Moved {
                task,
                project: None,
            },
            r#"{"group":"task","kind":"moved","task":"00000000-0000-0000-0000-000000000001","project":null}"#,
        ),
    ];
    for (event, json) in cases {
        let event = Event::Task(event);
        assert_eq!(to_json(&StoredEvent::from_event(&event)).unwrap(), json);
        assert_eq!(round_trip(&event), Some(event));
    }
}

#[test]
fn a_group_or_kind_from_a_newer_version_reads_as_unknown() {
    let new_kind: StoredEvent =
        from_json(r#"{"group":"task","kind":"tagged","task":"x"}"#).unwrap();
    let new_group: StoredEvent = from_json(r#"{"group":"calendar","kind":"x"}"#).unwrap();

    assert_eq!(new_kind.to_event().unwrap(), None);
    assert_eq!(new_group.to_event().unwrap(), None);
}

#[test]
fn a_value_the_domain_refuses_is_corrupt() {
    let json = r#"{"group":"task","kind":"renamed","task":"00000000-0000-0000-0000-000000000001","title":"  "}"#;
    let back: StoredEvent = from_json(json).unwrap();

    assert!(back.to_event().is_err());
}
