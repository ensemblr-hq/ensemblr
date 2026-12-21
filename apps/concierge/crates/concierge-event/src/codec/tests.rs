//! How events read and write as JSON, and what old or newer records read as.

use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, Folder, FolderMode, Grant,
    Harness, MachineId, ProjectId, RunMachines, SessionId, Skill, SkillName, Task, TaskId,
};
use uuid::Uuid;

use super::{StoredEvent, from_json, to_json};
use crate::event::{
    AutomationEvent, Event, FileContent, FilesEvent, NoticeRemedy, ProjectEvent, ProjectFile,
    ProjectFileRoot, ScratchFile, SkillEvent, TaskActivity, TaskEvent,
};
use crate::{BlobHash, BlobRef, BlobSeal};

fn task() -> Task {
    let access = Access::new(AccessLevel::FullAccess)
        .with_grant(Grant::ComputerUse)
        .unwrap();
    Task::new(
        TaskId::from_uuid(Uuid::from_u128(1)),
        SessionId::from_uuid(Uuid::from_u128(2)),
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
        Some(NoticeRemedy::Continue),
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

/// The saved Automation in `json`, a `saved` event.
fn saved_automation(json: &str) -> Automation {
    let Some(Event::Automation(AutomationEvent::Saved(automation))) =
        from_json::<StoredEvent>(json).unwrap().to_event().unwrap()
    else {
        panic!("not a saved Automation");
    };
    automation
}

/// A `saved` event for an Automation on Machine 2, with `machines` after
/// its `home_machine`.
fn saved_with_machines(machines: &str) -> String {
    format!(
        r#"{{"group":"automation","kind":"saved","automation":{{"id":"00000000-0000-0000-0000-000000000001","name":"A","prompt":"p","project":null,"folders":[],"access":{{"level":"sandboxed","browser_control":false,"computer_use":false}},"approval_mode":"ask","trigger":{{"kind":"terminal_command"}},"home_machine":"00000000-0000-0000-0000-000000000002"{machines}}}}}"#
    )
}

const MACHINE_2: MachineId = MachineId::from_uuid(Uuid::from_u128(2));
const MACHINE_3: MachineId = MachineId::from_uuid(Uuid::from_u128(3));

#[test]
fn an_automation_saved_before_run_machines_runs_on_its_home_machine_alone() {
    let automation = saved_automation(&saved_with_machines(""));

    assert_eq!(automation.machines(), &RunMachines::one(MACHINE_2));
}

#[test]
fn run_machines_a_newer_concierge_wrote_read_as_the_home_machine() {
    for machines in [
        r#","machines":{"kind":"nearest"}"#,
        r#","machines":{"kind":"nearest","within":3}"#,
    ] {
        let automation = saved_automation(&saved_with_machines(machines));

        assert_eq!(automation.machines(), &RunMachines::one(MACHINE_2));
    }
}

#[test]
fn an_automation_on_every_machine_saved_again_by_an_older_concierge_stays_on_every_machine() {
    let json = saved_with_machines("").replace(
        "00000000-0000-0000-0000-000000000002",
        "00000000-0000-0000-0000-000000000000",
    );

    assert_eq!(saved_automation(&json).machines(), &RunMachines::EVERY);
}

#[test]
fn an_empty_pick_of_run_machines_is_corrupt() {
    let json = saved_with_machines(r#","machines":{"kind":"only","machines":[]}"#);

    assert!(from_json::<StoredEvent>(&json).unwrap().to_event().is_err());
}

#[test]
fn run_machines_survive_a_round_trip_and_older_readers_get_the_first_as_home() {
    let base = saved_automation(&saved_with_machines(""));
    for (machines, home) in [
        (RunMachines::EVERY, Uuid::nil()),
        (
            RunMachines::only([MACHINE_3, MACHINE_2]).unwrap(),
            MACHINE_3.uuid(),
        ),
    ] {
        let event = Event::Automation(AutomationEvent::Saved(base.clone().with_machines(machines)));

        let json = to_json(&StoredEvent::from_event(&event)).unwrap();

        assert!(
            json.contains(&format!(r#""home_machine":"{home}""#)),
            "{json}"
        );
        assert_eq!(round_trip(&event), Some(event));
    }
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

const SKILL_TEXT: &str = "---\nname: pdf-forms\ndescription: Fill in PDF forms\n---\nUse it.\n";

fn skill() -> Skill {
    Skill::parse(SKILL_TEXT).unwrap()
}

fn skill_name() -> SkillName {
    SkillName::new("pdf-forms").unwrap()
}

#[test]
fn every_kind_of_skill_event_survives_a_round_trip_through_json() {
    for event in [
        SkillEvent::Saved(skill()),
        SkillEvent::Enabled {
            skill: skill_name(),
            enabled: false,
        },
        SkillEvent::Deleted {
            skill: skill_name(),
        },
    ] {
        let event = Event::Skill(event);

        assert_eq!(round_trip(&event), Some(event));
    }
}

#[test]
fn a_skill_event_is_written_as_the_skill_group_with_a_name() {
    let json = |event| to_json(&StoredEvent::from_event(&Event::Skill(event))).unwrap();

    assert_eq!(
        json(SkillEvent::Saved(skill())),
        r#"{"group":"skill","kind":"saved","name":"pdf-forms","text":"---\nname: pdf-forms\ndescription: Fill in PDF forms\n---\nUse it.\n"}"#
    );
    assert_eq!(
        json(SkillEvent::Enabled {
            skill: skill_name(),
            enabled: true,
        }),
        r#"{"group":"skill","kind":"enabled","name":"pdf-forms","enabled":true}"#
    );
    assert_eq!(
        json(SkillEvent::Deleted {
            skill: skill_name(),
        }),
        r#"{"group":"skill","kind":"deleted","name":"pdf-forms"}"#
    );
}

#[test]
fn a_skill_whose_name_differs_from_its_text_or_breaks_the_rules_is_corrupt() {
    let decode = |json: &str| from_json::<StoredEvent>(json).unwrap().to_event();

    assert!(
        decode(
            r#"{"group":"skill","kind":"saved","name":"other","text":"---\nname: pdf-forms\ndescription: d\n---\n"}"#
        )
        .is_err()
    );
    assert!(
        decode(r#"{"group":"skill","kind":"saved","name":"pdf-forms","text":"no front matter"}"#)
            .is_err()
    );
    assert!(
        decode(r#"{"group":"skill","kind":"enabled","name":"Bad Name","enabled":true}"#).is_err()
    );
    assert!(decode(r#"{"group":"skill","kind":"deleted","name":"-x"}"#).is_err());
}

#[test]
fn a_skill_kind_from_a_newer_version_reads_as_unknown() {
    let json = r#"{"group":"skill","kind":"renamed","name":"pdf-forms","to":"forms"}"#;
    let back: StoredEvent = from_json(json).unwrap();

    assert_eq!(back.to_event().unwrap(), None);
}

#[test]
fn a_skill_event_belongs_to_no_task_and_is_no_activity() {
    let event = Event::Skill(SkillEvent::Saved(skill()));

    assert_eq!(event.task(), None);
    assert!(!event.is_activity());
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
fn a_codex_task_is_written_with_its_harness_and_a_claude_code_task_without() {
    let codex = Event::Task(TaskEvent::Created(task().with_harness(Harness::Codex)));
    let claude = Event::Task(TaskEvent::Created(task()));

    let written = serde_json::to_value(StoredEvent::from_event(&codex)).unwrap();
    let default = serde_json::to_value(StoredEvent::from_event(&claude)).unwrap();

    assert_eq!(written["task"]["harness"], "codex");
    assert!(default["task"].get("harness").is_none());
    assert_eq!(round_trip(&codex), Some(codex));
    assert_eq!(round_trip(&claude), Some(claude));
}

#[test]
fn a_pi_task_is_written_with_its_harness() {
    let pi = Event::Task(TaskEvent::Created(task().with_harness(Harness::Pi)));

    let written = serde_json::to_value(StoredEvent::from_event(&pi)).unwrap();

    assert_eq!(written["task"]["harness"], "pi");
    assert_eq!(round_trip(&pi), Some(pi));
}

#[test]
fn a_task_recorded_before_harnesses_runs_on_claude_code_and_an_unknown_harness_is_corrupt() {
    let old = r#"{"group":"task","kind":"created","task":{"id":"00000000-0000-0000-0000-000000000001","claude_session":"00000000-0000-0000-0000-000000000002","project":null,"folders":[],"access":{"level":"sandboxed","browser_control":false,"computer_use":false},"approval_mode":"auto"}}"#;
    let unknown = old.replace(
        r#""approval_mode":"auto""#,
        r#""approval_mode":"auto","harness":"vibe""#,
    );

    let Some(Event::Task(TaskEvent::Created(task))) =
        from_json::<StoredEvent>(old).unwrap().to_event().unwrap()
    else {
        panic!("a created Task reads back as a created Task");
    };

    assert_eq!(task.harness(), Harness::ClaudeCode);
    assert!(
        from_json::<StoredEvent>(&unknown)
            .unwrap()
            .to_event()
            .is_err()
    );
}

#[test]
fn a_session_started_is_written_in_the_task_group_and_survives_a_round_trip() {
    let event = Event::Task(TaskEvent::SessionStarted {
        task: TaskId::from_uuid(Uuid::from_u128(1)),
        session: SessionId::from_uuid(Uuid::from_u128(9)),
    });

    let written = serde_json::to_value(StoredEvent::from_event(&event)).unwrap();

    assert_eq!(written["group"], "task");
    assert_eq!(written["kind"], "session_started");
    assert_eq!(written["session"], "00000000-0000-0000-0000-000000000009");
    assert_eq!(round_trip(&event), Some(event));
}

#[test]
fn a_harness_change_carries_the_model_it_starts_on_and_an_unknown_harness_is_corrupt() {
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    let to_codex = Event::Task(TaskEvent::HarnessChanged {
        task,
        harness: Harness::Codex,
        model: None,
        level: None,
    });
    let to_claude = Event::Task(TaskEvent::HarnessChanged {
        task,
        harness: Harness::ClaudeCode,
        model: Some(concierge_core::Model::new("opus").unwrap()),
        level: Some(concierge_core::ThinkingLevel::High),
    });

    let written = to_json(&StoredEvent::from_event(&to_codex)).unwrap();

    assert_eq!(
        written,
        r#"{"group":"task","kind":"harness_changed","task":"00000000-0000-0000-0000-000000000001","harness":"codex"}"#
    );
    assert_eq!(round_trip(&to_codex), Some(to_codex));
    assert_eq!(round_trip(&to_claude), Some(to_claude));
    let unknown = written.replace("codex", "vibe");
    assert!(
        from_json::<StoredEvent>(&unknown)
            .unwrap()
            .to_event()
            .is_err()
    );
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

const TASK_JSON: &str = "00000000-0000-0000-0000-000000000001";
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn abc() -> BlobRef {
    BlobRef {
        hash: BlobHash::of(b"abc"),
        size: 3,
        seal: None,
    }
}

fn pins(event: &Event, json: &str) {
    assert_eq!(to_json(&StoredEvent::from_event(event)).unwrap(), json);
    assert_eq!(round_trip(event).as_ref(), Some(event));
}

#[test]
fn a_folder_mapping_names_the_folder_and_where_it_is_here() {
    let folder = Folder::new("/Users/ada/notes").unwrap();
    let path = Folder::new("/home/ada/notes").unwrap();
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let task = TaskId::from_uuid(Uuid::from_u128(1));

    pins(
        &Event::Project(ProjectEvent::FolderMapped {
            project,
            folder: folder.clone(),
            path: Some(path.clone()),
        }),
        &format!(
            r#"{{"group":"project","kind":"folder_mapped","project":"{TASK_JSON}","folder":"/Users/ada/notes","path":"/home/ada/notes"}}"#
        ),
    );
    pins(
        &Event::Task(TaskEvent::FolderMapped {
            task,
            folder,
            path: None,
        }),
        &format!(
            r#"{{"group":"task","kind":"folder_mapped","task":"{TASK_JSON}","folder":"/Users/ada/notes","path":null}}"#
        ),
    );
}

#[test]
fn a_read_and_write_folder_is_written_as_before_and_a_read_only_one_says_so() {
    let folder = Folder::new("/home/ada/notes").unwrap();
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let task = TaskId::from_uuid(Uuid::from_u128(1));

    pins(
        &Event::Project(ProjectEvent::FolderAttached {
            project,
            folder: folder.clone(),
            mode: FolderMode::ReadAndWrite,
        }),
        &format!(
            r#"{{"group":"project","kind":"folder_attached","project":"{TASK_JSON}","folder":"/home/ada/notes"}}"#
        ),
    );
    pins(
        &Event::Task(TaskEvent::FolderAttached {
            task,
            folder: folder.clone(),
            mode: FolderMode::ReadOnly,
        }),
        &format!(
            r#"{{"group":"task","kind":"folder_attached","task":"{TASK_JSON}","folder":"/home/ada/notes","mode":"read_only"}}"#
        ),
    );
    pins(
        &Event::Task(TaskEvent::FolderModeChanged {
            task,
            folder: folder.clone(),
            mode: FolderMode::ReadAndWrite,
        }),
        &format!(
            r#"{{"group":"task","kind":"folder_mode_changed","task":"{TASK_JSON}","folder":"/home/ada/notes","mode":"read_and_write"}}"#
        ),
    );
    pins(
        &Event::Project(ProjectEvent::FolderModeChanged {
            project,
            folder,
            mode: FolderMode::ReadOnly,
        }),
        &format!(
            r#"{{"group":"project","kind":"folder_mode_changed","project":"{TASK_JSON}","folder":"/home/ada/notes","mode":"read_only"}}"#
        ),
    );
}

#[test]
fn a_folder_mode_a_newer_concierge_wrote_reads_as_read_only() {
    let json = format!(
        r#"{{"group":"task","kind":"folder_attached","task":"{TASK_JSON}","folder":"/home/ada/notes","mode":"append_only"}}"#
    );

    let event = from_json::<StoredEvent>(&json).unwrap().to_event().unwrap();

    assert_eq!(
        event,
        Some(Event::Task(TaskEvent::FolderAttached {
            task: TaskId::from_uuid(Uuid::from_u128(1)),
            folder: Folder::new("/home/ada/notes").unwrap(),
            mode: FolderMode::ReadOnly,
        }))
    );
}

#[test]
fn a_task_and_a_project_keep_their_read_only_folders() {
    let notes = Folder::new("/home/me/notes").unwrap();
    let task = task().with_folder_mode(notes.clone(), FolderMode::ReadOnly);
    let project = concierge_core::Project::new(
        ProjectId::from_uuid(Uuid::from_u128(3)),
        concierge_core::Name::new("Taxes").unwrap(),
    )
    .with_folder(notes.clone())
    .with_folder_mode(notes, FolderMode::ReadOnly);

    for event in [
        Event::Task(TaskEvent::Created(task)),
        Event::Project(ProjectEvent::Created(project)),
    ] {
        assert_eq!(round_trip(&event), Some(event));
    }
}

#[test]
fn a_task_recorded_before_folders_could_be_read_only_reads_every_folder_as_writable() {
    let json = to_json(&StoredEvent::from_event(&Event::Task(TaskEvent::Created(
        task(),
    ))))
    .unwrap();

    assert!(!json.contains("read_only"));
    let Some(Event::Task(TaskEvent::Created(read))) =
        from_json::<StoredEvent>(&json).unwrap().to_event().unwrap()
    else {
        panic!("not a created Task");
    };
    assert_eq!(read.read_only_marks(), []);
}

#[test]
fn a_folder_mapping_that_is_not_an_absolute_path_is_corrupt() {
    let json = format!(
        r#"{{"group":"task","kind":"folder_mapped","task":"{TASK_JSON}","folder":"/Users/ada/notes","path":"notes"}}"#
    );

    assert!(from_json::<StoredEvent>(&json).unwrap().to_event().is_err());
}

#[test]
fn a_stored_scratch_names_each_file_and_what_became_of_it() {
    let event = Event::Files(FilesEvent::ScratchStored {
        task: TaskId::from_uuid(Uuid::from_u128(1)),
        files: vec![
            ScratchFile {
                path: "notes/a.txt".into(),
                content: FileContent::Stored(abc()),
            },
            ScratchFile {
                path: "big.bin".into(),
                content: FileContent::TooLarge { size: 99 },
            },
            ScratchFile {
                path: "old.txt".into(),
                content: FileContent::Removed,
            },
        ],
    });

    pins(
        &event,
        &format!(
            r#"{{"group":"files","kind":"scratch_stored","task":"{TASK_JSON}","files":[{{"path":"notes/a.txt","content":{{"state":"stored","hash":"{ABC}","size":3}}}},{{"path":"big.bin","content":{{"state":"too_large","size":99}}}},{{"path":"old.txt","content":{{"state":"removed"}}}}]}}"#
        ),
    );
}

#[test]
fn a_stored_session_part_names_its_blob() {
    let event = Event::Files(FilesEvent::SessionStored {
        task: TaskId::from_uuid(Uuid::from_u128(1)),
        session: SessionId::from_uuid(Uuid::from_u128(2)),
        part: 4,
        blob: abc(),
    });

    pins(
        &event,
        &format!(
            r#"{{"group":"files","kind":"session_stored","task":"{TASK_JSON}","session":"00000000-0000-0000-0000-000000000002","part":4,"blob":{{"hash":"{ABC}","size":3}}}}"#
        ),
    );
}

#[test]
fn an_encrypted_blob_carries_its_name_and_key_and_an_older_one_reads_without() {
    let sealed = BlobRef {
        seal: Some(BlobSeal {
            name: BlobHash::from_bytes([0xab; 32]),
            key: [7; 32],
        }),
        ..abc()
    };
    let name = "ab".repeat(32);
    let key = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    pins(
        &Event::Files(FilesEvent::SessionStored {
            task,
            session: SessionId::from_uuid(Uuid::from_u128(2)),
            part: 0,
            blob: sealed,
        }),
        &format!(
            r#"{{"group":"files","kind":"session_stored","task":"{TASK_JSON}","session":"00000000-0000-0000-0000-000000000002","part":0,"blob":{{"hash":"{ABC}","size":3,"name":"{name}","key":"{key}"}}}}"#
        ),
    );
    pins(
        &Event::Files(FilesEvent::ScratchStored {
            task,
            files: vec![ScratchFile {
                path: "a.txt".into(),
                content: FileContent::Stored(sealed),
            }],
        }),
        &format!(
            r#"{{"group":"files","kind":"scratch_stored","task":"{TASK_JSON}","files":[{{"path":"a.txt","content":{{"state":"stored","hash":"{ABC}","size":3,"name":"{name}","key":"{key}"}}}}]}}"#
        ),
    );

    // A name without its key is as good as none: the file is left out.
    let half: StoredEvent = from_json(&format!(
        r#"{{"group":"files","kind":"session_stored","task":"{TASK_JSON}","session":"{TASK_JSON}","part":0,"blob":{{"hash":"{ABC}","size":3,"name":"{name}"}}}}"#
    ))
    .unwrap();
    assert!(matches!(
        half.to_event().unwrap(),
        Some(Event::Files(FilesEvent::SessionStored { blob, .. })) if blob.seal.is_none()
    ));
    let bad_key: StoredEvent = from_json(&format!(
        r#"{{"group":"files","kind":"session_stored","task":"{TASK_JSON}","session":"{TASK_JSON}","part":0,"blob":{{"hash":"{ABC}","size":3,"name":"{name}","key":"AAAA"}}}}"#
    ))
    .unwrap();
    assert!(bad_key.to_event().is_err());
    assert!(!format!("{:?}", sealed.seal.unwrap()).contains("key"));
}

#[test]
fn a_stored_project_file_names_its_root_and_the_version_it_came_from() {
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let file = |root, path: &str| ProjectFile {
        root,
        path: path.into(),
    };

    pins(
        &Event::Files(FilesEvent::ProjectFileStored {
            project,
            file: file(ProjectFileRoot::Directory, "CLAUDE.md"),
            content: FileContent::Stored(abc()),
            base: Some(BlobHash::of(b"abc")),
        }),
        &format!(
            r#"{{"group":"files","kind":"project_file_stored","project":"{TASK_JSON}","file":{{"root":"directory","path":"CLAUDE.md"}},"content":{{"state":"stored","hash":"{ABC}","size":3}},"base":"{ABC}"}}"#
        ),
    );
    pins(
        &Event::Files(FilesEvent::ProjectFileStored {
            project,
            file: file(ProjectFileRoot::Memory, "MEMORY.md"),
            content: FileContent::Removed,
            base: None,
        }),
        &format!(
            r#"{{"group":"files","kind":"project_file_stored","project":"{TASK_JSON}","file":{{"root":"memory","path":"MEMORY.md"}},"content":{{"state":"removed"}}}}"#
        ),
    );
}

#[test]
fn a_stored_file_cannot_land_outside_its_directory() {
    for path in ["", "/etc/passwd", "../x", "a/../../x", "a/..", "."] {
        let scratch = format!(
            r#"{{"group":"files","kind":"scratch_stored","task":"{TASK_JSON}","files":[{{"path":{path:?},"content":{{"state":"removed"}}}}]}}"#
        );
        let project = format!(
            r#"{{"group":"files","kind":"project_file_stored","project":"{TASK_JSON}","file":{{"root":"memory","path":{path:?}}},"content":{{"state":"removed"}}}}"#
        );

        for json in [scratch, project] {
            let stored: StoredEvent = from_json(&json).unwrap();
            assert!(stored.to_event().is_err(), "{path:?} was accepted");
        }
    }
}

#[test]
fn a_stored_file_has_one_spelling_of_its_path() {
    let reads = |path: &str| {
        let scratch = format!(
            r#"{{"group":"files","kind":"scratch_stored","task":"{TASK_JSON}","files":[{{"path":{path:?},"content":{{"state":"removed"}}}}]}}"#
        );
        let project = format!(
            r#"{{"group":"files","kind":"project_file_stored","project":"{TASK_JSON}","file":{{"root":"memory","path":{path:?}}},"content":{{"state":"removed"}}}}"#
        );
        [scratch, project]
            .iter()
            .map(|json| from_json::<StoredEvent>(json).unwrap().to_event().is_ok())
            .collect::<Vec<_>>()
    };

    assert_eq!(reads("a/b"), [true, true]);
    for path in ["a//b", "a/./b", "a/b/", "a/b//", "./a/b"] {
        assert_eq!(reads(path), [false, false], "{path:?} was accepted");
    }
}

#[test]
fn a_projects_directory_syncs_only_instructions_and_their_conflict_copies() {
    let reads = |root: &str, path: &str| {
        let json = format!(
            r#"{{"group":"files","kind":"project_file_stored","project":"{TASK_JSON}","file":{{"root":"{root}","path":{path:?}}},"content":{{"state":"removed"}}}}"#
        );
        from_json::<StoredEvent>(&json).unwrap().to_event().is_ok()
    };

    for path in [
        "CLAUDE.md",
        "CLAUDE.conflict-studio.md",
        "CLAUDE.conflict-.md",
    ] {
        assert!(reads("directory", path), "{path:?} was refused");
    }
    for path in [
        ".mcp.json",
        ".claude/settings.json",
        ".claude/settings.local.json",
        "claude.md",
        "notes/CLAUDE.md",
        "CLAUDE.md.bak",
        "CLAUDE.conflict-studio.txt",
        "CLAUDE.conflict-a/b.md",
        "CLAUDE.conflict-",
    ] {
        assert!(!reads("directory", path), "{path:?} was accepted");
    }
    // Memory holds any file of the Memory directory.
    for path in ["MEMORY.md", ".mcp.json", "notes/a.md", "notes/.hidden"] {
        assert!(reads("memory", path), "{path:?} was refused");
    }
}

#[test]
fn a_stored_file_with_a_bad_hash_is_corrupt() {
    let json = format!(
        r#"{{"group":"files","kind":"session_stored","task":"{TASK_JSON}","session":"{TASK_JSON}","part":0,"blob":{{"hash":"abc","size":3}}}}"#
    );

    assert!(from_json::<StoredEvent>(&json).unwrap().to_event().is_err());
}

#[test]
fn files_from_a_newer_version_read_as_unknown() {
    let unknown = |json: String| from_json::<StoredEvent>(&json).unwrap().to_event().unwrap();
    let new_kind = format!(r#"{{"group":"files","kind":"stored_elsewhere","task":"{TASK_JSON}"}}"#);
    let new_state = format!(
        r#"{{"group":"files","kind":"scratch_stored","task":"{TASK_JSON}","files":[{{"path":"a","content":{{"state":"moved"}}}}]}}"#
    );
    let new_root = format!(
        r#"{{"group":"files","kind":"project_file_stored","project":"{TASK_JSON}","file":{{"root":"cloud","path":"a"}},"content":{{"state":"removed"}}}}"#
    );

    assert_eq!(unknown(new_kind), None);
    assert_eq!(unknown(new_state), None);
    assert_eq!(unknown(new_root), None);
}

#[test]
fn a_files_event_belongs_to_its_task_but_is_never_activity() {
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    let scratch = Event::Files(FilesEvent::ScratchStored {
        task,
        files: Vec::new(),
    });
    let session = Event::Files(FilesEvent::SessionStored {
        task,
        session: SessionId::from_uuid(Uuid::from_u128(2)),
        part: 0,
        blob: abc(),
    });
    let project_file = Event::Files(FilesEvent::ProjectFileStored {
        project: ProjectId::from_uuid(Uuid::from_u128(1)),
        file: ProjectFile {
            root: ProjectFileRoot::Directory,
            path: "CLAUDE.md".into(),
        },
        content: FileContent::Removed,
        base: None,
    });

    assert_eq!(scratch.task(), Some(task));
    assert_eq!(session.task(), Some(task));
    assert_eq!(project_file.task(), None);
    for event in [&scratch, &session, &project_file] {
        assert!(!event.is_activity());
        assert_eq!(event.place(crate::Hlc::from_packed(1).unwrap()), None);
    }
}

#[test]
fn mapping_a_task_folder_is_not_activity() {
    let event = Event::Task(TaskEvent::FolderMapped {
        task: TaskId::from_uuid(Uuid::from_u128(1)),
        folder: Folder::new("/a").unwrap(),
        path: None,
    });

    assert!(!event.is_activity());
}

#[test]
fn inviting_and_removing_a_collaborator_name_the_account_and_its_address() {
    let account = concierge_core::AccountId::from_uuid(Uuid::from_u128(7));
    let email = concierge_core::EmailAddress::parse("bo@example.com").unwrap();
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    pins(
        &Event::Task(TaskEvent::CollaboratorInvited {
            task,
            account,
            email: email.clone(),
            public_key: None,
        }),
        &format!(
            r#"{{"group":"task","kind":"collaborator_invited","task":"{TASK_JSON}","account":"00000000-0000-0000-0000-000000000007","email":"bo@example.com"}}"#
        ),
    );
    pins(
        &Event::Task(TaskEvent::CollaboratorInvited {
            task,
            account,
            email: email.clone(),
            public_key: Some("cGs=".to_owned()),
        }),
        &format!(
            r#"{{"group":"task","kind":"collaborator_invited","task":"{TASK_JSON}","account":"00000000-0000-0000-0000-000000000007","email":"bo@example.com","public_key":"cGs="}}"#
        ),
    );
    pins(
        &Event::Task(TaskEvent::CollaboratorRemoved {
            task,
            account,
            email: email.clone(),
            epoch: None,
        }),
        &format!(
            r#"{{"group":"task","kind":"collaborator_removed","task":"{TASK_JSON}","account":"00000000-0000-0000-0000-000000000007","email":"bo@example.com"}}"#
        ),
    );
    pins(
        &Event::Task(TaskEvent::CollaboratorRemoved {
            task,
            account,
            email,
            epoch: Some(3),
        }),
        &format!(
            r#"{{"group":"task","kind":"collaborator_removed","task":"{TASK_JSON}","account":"00000000-0000-0000-0000-000000000007","email":"bo@example.com","epoch":3}}"#
        ),
    );
}

#[test]
fn a_collaborator_with_an_address_that_is_not_one_is_corrupt() {
    let json = format!(
        r#"{{"group":"task","kind":"collaborator_invited","task":"{TASK_JSON}","account":"00000000-0000-0000-0000-000000000007","email":"nobody"}}"#
    );
    let back: StoredEvent = from_json(&json).unwrap();

    assert!(back.to_event().is_err());
}

#[test]
fn a_tombstone_names_its_task_and_nothing_else_and_changes_nothing() {
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    let payload = super::tombstone(task);

    assert_eq!(
        payload,
        format!(r#"{{"group":"tombstone","task":"{TASK_JSON}"}}"#)
    );
    assert_eq!(
        to_json(&StoredEvent::Tombstone {
            task: Some(task.uuid())
        })
        .unwrap(),
        payload
    );
    assert_eq!(super::tombstoned(&payload), Some(task));
    assert_eq!(super::decode_event(&payload).unwrap(), None);
}

#[test]
fn only_a_tombstone_reads_as_one() {
    let renamed =
        format!(r#"{{"group":"task","kind":"renamed","task":"{TASK_JSON}","title":"x"}}"#);

    assert_eq!(super::tombstoned(&renamed), None);
    assert_eq!(super::tombstoned("not json"), None);
    assert!(!super::is_tombstone(&renamed));
    assert!(!super::is_tombstone("not json"));
}

#[test]
fn a_bare_tombstone_names_nothing_and_changes_nothing() {
    let task = TaskId::from_uuid(Uuid::from_u128(1));

    assert_eq!(super::BARE_TOMBSTONE, r#"{"group":"tombstone"}"#);
    assert_eq!(
        to_json(&StoredEvent::Tombstone { task: None }).unwrap(),
        super::BARE_TOMBSTONE
    );
    assert_eq!(super::tombstone_of(None), super::BARE_TOMBSTONE);
    assert_eq!(super::tombstone_of(Some(task)), super::tombstone(task));
    assert_eq!(super::tombstoned(super::BARE_TOMBSTONE), None);
    assert!(super::is_tombstone(super::BARE_TOMBSTONE));
    assert!(super::is_tombstone(&super::tombstone(task)));
    assert_eq!(super::decode_event(super::BARE_TOMBSTONE).unwrap(), None);
}

#[test]
fn an_account_pick_names_the_account_or_null_for_this_machine_only() {
    let task = TaskId::from_uuid(Uuid::from_u128(1));
    let account = concierge_core::AccountId::from_uuid(Uuid::from_u128(7));
    let picked = Event::Task(TaskEvent::AccountPicked {
        task,
        account: concierge_core::AccountChoice::Account(account),
    });
    let here = Event::Task(TaskEvent::AccountPicked {
        task,
        account: concierge_core::AccountChoice::ThisMachineOnly,
    });

    assert_eq!(
        to_json(&StoredEvent::from_event(&picked)).unwrap(),
        format!(
            r#"{{"group":"task","kind":"account_picked","task":"{TASK_JSON}","account":"00000000-0000-0000-0000-000000000007"}}"#
        )
    );
    assert_eq!(
        to_json(&StoredEvent::from_event(&here)).unwrap(),
        format!(
            r#"{{"group":"task","kind":"account_picked","task":"{TASK_JSON}","account":null}}"#
        )
    );
    assert_eq!(round_trip(&picked), Some(picked.clone()));
    assert_eq!(round_trip(&here), Some(here));
    assert!(!picked.is_activity());
}

#[test]
fn a_project_and_a_task_keep_their_linked_ensemblr_projects_through_json() {
    let web = concierge_core::EnsemblrProject::new("web", "Website").unwrap();
    let project = concierge_core::Project::new(
        ProjectId::from_uuid(Uuid::from_u128(3)),
        concierge_core::Name::new("Taxes").unwrap(),
    )
    .with_ensemblr_projects(vec![web.clone()]);
    for event in [
        Event::Project(ProjectEvent::Created(project)),
        Event::Task(TaskEvent::Created(task().with_ensemblr_projects(vec![web]))),
    ] {
        assert_eq!(round_trip(&event), Some(event));
    }
}

#[test]
fn a_linked_ensemblr_project_without_an_id_reads_as_corrupt() {
    let json = r#"{"group":"task","kind":"ensemblr_projects_set","task":"00000000-0000-0000-0000-000000000001","projects":[{"id":" ","name":"Website"}]}"#;
    assert!(from_json::<StoredEvent>(json).unwrap().to_event().is_err());
}

/// Optional origins round-trip while legacy records still decode.
#[test]
fn ensemblr_link_origins_are_optional_in_the_log() {
    let old = r#"{"group":"task","kind":"ensemblr_projects_set","task":"00000000-0000-0000-0000-000000000001","projects":[{"id":"a","name":"Website"}]}"#;
    assert!(from_json::<StoredEvent>(old).unwrap().to_event().is_ok());
    let link = concierge_core::EnsemblrProject::new("a", "Website")
        .unwrap()
        .with_origin(Some("github.com/o/r".to_owned()))
        .unwrap();
    let event = Event::Task(TaskEvent::Created(
        task().with_ensemblr_projects(vec![link]),
    ));
    assert_eq!(round_trip(&event), Some(event));
}
