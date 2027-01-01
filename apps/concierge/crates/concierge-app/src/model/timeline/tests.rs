use concierge_client::{
    AnsweredQuestion, Author, Entry, EntryId, EntryKind, HeldMessage, NoticeRemedy,
    PermissionPrompt, QuestionPrompt, QuestionResolution, Resolution, TaskInfo, TaskState,
    TaskStatus, TurnOutcome, Update,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AskReason, Grant, MachineId, OutputChange, TaskId, TurnFailure,
};

use super::{AnsweredQuestions, Item, NoticeText, Timeline, ToolCall, ToolResult};

const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";
const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

/// The `sequence`th entry of the fixture Machine, of `kind`, written at
/// `sequence`.
pub(crate) fn entry(sequence: u64, kind: EntryKind) -> Entry {
    Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence,
        },
        at: sequence,
        kind,
        subagent: None,
    }
}

/// The message `text` by `author`, as the `sequence`th entry.
pub(crate) fn message(sequence: u64, author: Author, text: &str) -> Entry {
    entry(
        sequence,
        EntryKind::Message {
            author,
            text: text.to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: None,
        },
    )
}

/// A Task state with `partial` as its streaming answer and `prompts` waiting, for timeline tests.
pub(crate) fn state(partial: Option<&str>, prompts: Vec<PermissionPrompt>) -> TaskState {
    TaskState {
        task: TaskInfo {
            id: TASK.parse::<TaskId>().unwrap(),
            title: None,
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            harness: concierge_core::Harness::ClaudeCode,
            harness_missing: false,
            can_change_harness: false,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
            place: 0,
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
        },
        last_entry: None,
        answers: Vec::new(),
        partial: partial.map(str::to_owned),
        prompts,
        questions: Vec::new(),
        options: concierge_client::ClaudeOptions::default(),
        context_window: None,
        subagents: Vec::new(),
        held: Vec::new(),
        waiting: Vec::new(),
        sharing: concierge_client::Sharing::default(),
        typing: Vec::new(),
    }
}

fn prompt(request: &str) -> PermissionPrompt {
    PermissionPrompt {
        request: request.to_owned(),
        tool: "Write".to_owned(),
        display_name: None,
        description: Some("Write notes.md".to_owned()),
        input: "{}".to_owned(),
        reason: None,
        blocked_path: None,
        why: AskReason::ApprovalMode,
        trigger: None,
        allow_for_task: None,
        agent: None,
    }
}

#[test]
fn streaming_text_shows_until_claudes_message_lands() {
    let mut timeline = Timeline::new(vec![message(1, Author::User, "hi")], &state(None, vec![]));

    timeline.apply(Update::Text {
        delta: "Hel".to_owned(),
    });
    timeline.apply(Update::Text {
        delta: "lo".to_owned(),
    });
    assert_eq!(timeline.partial(), Some("Hello"));

    timeline.apply(Update::Entry {
        entry: message(2, Author::Claude, "Hello"),
    });
    assert_eq!(timeline.partial(), None);
    assert_eq!(timeline.items().len(), 2);
}

#[test]
fn an_entry_already_shown_is_not_shown_twice() {
    let mut timeline = Timeline::new(vec![message(1, Author::User, "hi")], &state(None, vec![]));

    timeline.apply(Update::Entry {
        entry: message(1, Author::User, "hi"),
    });

    assert_eq!(timeline.items().len(), 1);
}

#[test]
fn a_tool_result_completes_its_call() {
    let mut timeline = Timeline::default();
    timeline.apply(Update::Entry {
        entry: entry(
            1,
            EntryKind::ToolCall {
                call: "c1".to_owned(),
                tool: "Write".to_owned(),
                input: "{}".to_owned(),
            },
        ),
    });
    timeline.apply(Update::Entry {
        entry: entry(
            2,
            EntryKind::ToolResult {
                call: "c1".to_owned(),
                output: "ok".to_owned(),
                failed: false,
                refused: false,
                cause: None,
            },
        ),
    });

    assert_eq!(
        timeline.items(),
        [Item::Tool(ToolCall {
            call: "c1".to_owned(),
            tool: "Write".to_owned(),
            input: "{}".to_owned(),
            result: Some(ToolResult {
                output: "ok".to_owned(),
                failed: false,
                refused: false,
                cause: None,
            }),
            agent: None,
        })]
    );
}

#[test]
fn a_tool_call_is_summed_up_by_the_file_or_command_it_names() {
    let tool = |input: &str| ToolCall {
        call: "c1".to_owned(),
        tool: "Bash".to_owned(),
        input: input.to_owned(),
        result: None,
        agent: None,
    };

    assert_eq!(
        tool(r#"{"command": "ls -la\npwd", "description": "List"}"#).summary(),
        "ls -la"
    );
    assert_eq!(
        tool(r#"{"file_path": "/tmp/a.md", "content": "x"}"#).summary(),
        "/tmp/a.md"
    );
    assert_eq!(tool("not json").summary(), "not json");
    assert_eq!(tool(&"x".repeat(200)).summary().chars().count(), 161);
}

#[test]
fn a_resolved_permission_request_leaves_the_waiting_ones() {
    let mut timeline = Timeline::new(Vec::new(), &state(None, vec![prompt("r1")]));
    timeline.apply(Update::PermissionRequested {
        prompt: prompt("r2"),
    });

    timeline.apply(Update::PermissionResolved {
        request: "r1".to_owned(),
        resolution: Resolution::Allowed,
    });

    let waiting: Vec<&str> = timeline
        .prompts()
        .iter()
        .map(|prompt| prompt.request.as_str())
        .collect();
    assert_eq!(waiting, ["r2"]);
}

#[test]
fn a_permission_request_sent_again_replaces_its_card() {
    let mut timeline = Timeline::new(Vec::new(), &state(None, vec![prompt("r1")]));
    let mut judged_again = prompt("r1");
    judged_again.allow_for_task = Some("rm".to_owned());

    timeline.apply(Update::PermissionRequested {
        prompt: judged_again.clone(),
    });

    assert_eq!(timeline.prompts(), [judged_again]);
}

#[test]
fn outputs_list_each_file_once() {
    let mut timeline = Timeline::default();
    for (sequence, path) in [(1, "a.md"), (2, "b.md"), (3, "a.md")] {
        timeline.apply(Update::Entry {
            entry: entry(
                sequence,
                EntryKind::Output {
                    path: path.into(),
                    change: OutputChange::Created,
                    work_file: false,
                },
            ),
        });
    }

    let outputs: Vec<String> = timeline
        .outputs()
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    assert_eq!(outputs, ["a.md", "b.md"]);
}

#[test]
fn work_files_are_listed_apart_from_the_outputs_each_once() {
    let mut timeline = Timeline::default();
    for (sequence, path, work_file) in [
        (1, ".work/page-1.yml", true),
        (2, "report.md", false),
        (3, ".playwright-cli/console-2.log", true),
        (4, ".work/page-1.yml", true),
    ] {
        timeline.apply(Update::Entry {
            entry: entry(
                sequence,
                EntryKind::Output {
                    path: path.into(),
                    change: OutputChange::Created,
                    work_file,
                },
            ),
        });
    }

    let shown = |paths: Vec<&std::path::PathBuf>| -> Vec<String> {
        paths
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    };
    assert_eq!(shown(timeline.outputs()), ["report.md"]);
    assert_eq!(
        shown(timeline.work_files()),
        [".work/page-1.yml", ".playwright-cli/console-2.log"]
    );
    assert!(timeline.has_files());
    assert!(!Timeline::default().has_files());
}

#[test]
fn an_interrupted_turn_drops_its_partial_answer_and_says_so() {
    let mut timeline = Timeline::new(Vec::new(), &state(Some("Half"), vec![]));

    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Interrupted,
    });

    assert_eq!(timeline.partial(), None);
    assert_eq!(
        timeline.items(),
        [Item::Notice {
            text: NoticeText::Stopped,
            remedy: None
        }]
    );
}

#[test]
fn a_failed_turn_the_daemon_didnt_record_says_so_at_the_end_of_the_history() {
    let mut timeline = Timeline::new(
        vec![
            message(1, Author::User, "First"),
            message(2, Author::Claude, "Done."),
            message(3, Author::User, "Second"),
        ],
        &TaskState {
            task: TaskInfo {
                status: TaskStatus::Working,
                ..state(None, vec![]).task
            },
            ..state(None, vec![])
        },
    );

    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Failed {
            message: "claude exited".to_owned(),
        },
    });

    let Some(Item::Failure(failed)) = timeline.items().get(3) else {
        panic!("no failure in {:?}", timeline.items());
    };
    assert_eq!(failed.message, "claude exited");
    assert_eq!(failed.cause.cause.failure, TurnFailure::Other);
    assert_eq!(failed.cause.cause.detail.as_deref(), Some("claude exited"));
}

#[test]
fn a_stopped_turn_is_remembered_as_stopped() {
    let mut timeline = Timeline::new(
        vec![message(1, Author::User, "Go")],
        &TaskState {
            task: TaskInfo {
                status: TaskStatus::Working,
                ..state(None, vec![]).task
            },
            ..state(None, vec![])
        },
    );

    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Interrupted,
    });

    assert!(timeline.was_interrupted(0));
}

#[test]
fn a_task_read_while_failed_marks_no_turn_failed() {
    let failed = TaskState {
        task: TaskInfo {
            status: TaskStatus::Failed {
                message: "Claude stopped.".to_owned(),
            },
            ..state(None, vec![]).task
        },
        ..state(None, vec![])
    };

    let timeline = Timeline::new(
        vec![
            message(1, Author::User, "First"),
            message(2, Author::Claude, "Done."),
            message(3, Author::User, "Second"),
        ],
        &failed,
    );

    // Its `claude` may have ended between turns, after the last one went
    // fine.
    assert!(
        timeline
            .items()
            .iter()
            .all(|item| matches!(item, Item::Message { .. }))
    );
}

#[test]
fn a_refused_call_is_no_failure() {
    let mut timeline = Timeline::default();
    timeline.apply(Update::Entry {
        entry: entry(
            1,
            EntryKind::ToolCall {
                call: "c1".to_owned(),
                tool: "Write".to_owned(),
                input: "{}".to_owned(),
            },
        ),
    });
    timeline.apply(Update::Entry {
        entry: entry(
            2,
            EntryKind::ToolResult {
                call: "c1".to_owned(),
                output: "The user refused to let Claude use this tool.".to_owned(),
                failed: true,
                refused: true,
                cause: None,
            },
        ),
    });

    let Some(Item::Tool(ToolCall {
        result: Some(result),
        ..
    })) = timeline.items().first()
    else {
        panic!("no finished call in {:?}", timeline.items());
    };
    assert!(result.refused);
    assert!(!result.is_failure());
}

#[test]
fn a_notice_keeps_where_the_user_can_deal_with_it() {
    let remedy = NoticeRemedy::NetworkSettings {
        refused: vec!["mcp.linear.app".to_owned()],
    };
    let timeline = Timeline::new(
        vec![entry(
            1,
            EntryKind::Notice {
                text: "The MCP server \"linear\" didn't start.".to_owned(),
                remedy: Some(remedy.clone()),
                cause: None,
            },
        )],
        &state(None, vec![]),
    );

    assert_eq!(
        timeline.items(),
        [Item::Notice {
            text: NoticeText::Said("The MCP server \"linear\" didn't start.".to_owned()),
            remedy: Some(remedy),
        }]
    );
}

#[test]
fn only_a_message_from_the_user_counts_as_writing_after_a_notice() {
    let stopped = entry(
        2,
        EntryKind::Notice {
            text: "Claude stopped because the Task's Connectors changed.".to_owned(),
            remedy: Some(NoticeRemedy::Continue),
            cause: None,
        },
    );
    let answered = Timeline::new(
        vec![
            message(1, Author::User, "Start"),
            stopped.clone(),
            message(3, Author::Claude, "Hello"),
        ],
        &state(None, vec![]),
    );
    let continued = Timeline::new(
        vec![
            message(1, Author::User, "Start"),
            stopped,
            message(3, Author::User, "Continue"),
        ],
        &state(None, vec![]),
    );

    assert!(!answered.user_wrote_after(1));
    assert!(continued.user_wrote_after(1));
}

#[test]
fn a_grant_switched_on_says_so_and_a_new_level_says_the_level() {
    let timeline = Timeline::new(
        vec![
            entry(
                1,
                EntryKind::GrantsChanged {
                    switched_on: vec![Grant::ComputerUse],
                    switched_off: Vec::new(),
                },
            ),
            entry(
                2,
                EntryKind::AccessChanged {
                    access: AccessLevel::HomeAccess,
                    grants: Vec::new(),
                },
            ),
        ],
        &state(None, vec![]),
    );

    assert_eq!(
        notices(&timeline),
        [
            "Computer use switched on.",
            "Access level changed to Home access."
        ]
    );
}

#[test]
fn a_folder_attached_or_switched_read_only_says_so() {
    let timeline = Timeline::new(
        vec![
            entry(
                1,
                EntryKind::FolderAttached {
                    path: "/home/ada/Photos".into(),
                    read_only: true,
                },
            ),
            entry(
                2,
                EntryKind::FolderModeChanged {
                    path: "/home/ada/Photos".into(),
                    read_only: false,
                },
            ),
            entry(
                3,
                EntryKind::FolderModeChanged {
                    path: "/home/ada/Taxes".into(),
                    read_only: true,
                },
            ),
        ],
        &state(None, vec![]),
    );

    assert_eq!(
        notices(&timeline),
        [
            "Attached the Folder /home/ada/Photos, read only.",
            "Made the Folder /home/ada/Photos read and write.",
            "Made the Folder /home/ada/Taxes read only."
        ]
    );
}

#[test]
fn a_task_joined_mid_answer_shows_what_claude_wrote_so_far() {
    let timeline = Timeline::new(
        vec![message(1, Author::User, "hi")],
        &state(Some("Hel"), vec![prompt("r1")]),
    );

    assert_eq!(timeline.items().len(), 1);
    assert_eq!(timeline.partial(), Some("Hel"));
    assert_eq!(timeline.prompts().len(), 1);
}

fn asked(sequence: u64, call: &str) -> Entry {
    entry(
        sequence,
        EntryKind::ToolCall {
            call: call.to_owned(),
            tool: "AskUserQuestion".to_owned(),
            input: "{}".to_owned(),
        },
    )
}

fn answered(sequence: u64, call: Option<&str>) -> Entry {
    entry(
        sequence,
        EntryKind::Questions {
            call: call.map(str::to_owned),
            questions: vec![answered_format()],
            declined: false,
        },
    )
}

fn answered_format() -> AnsweredQuestion {
    AnsweredQuestion {
        header: "Format".to_owned(),
        question: "Which format?".to_owned(),
        answer: Some("Summary".to_owned()),
        notes: None,
    }
}

fn result(sequence: u64, call: &str) -> Entry {
    entry(
        sequence,
        EntryKind::ToolResult {
            call: call.to_owned(),
            output: "User has answered your questions".to_owned(),
            failed: false,
            refused: false,
            cause: None,
        },
    )
}

#[test]
fn answered_questions_take_the_place_of_the_call_that_asked_them() {
    let history = vec![
        message(1, Author::User, "Write the report"),
        asked(2, "toolu_1"),
        answered(3, Some("toolu_1")),
        result(4, "toolu_1"),
    ];

    let timeline = Timeline::new(history, &state(None, vec![]));

    assert_eq!(
        timeline.items().get(1..),
        Some(
            &[Item::Questions(AnsweredQuestions {
                questions: vec![answered_format()],
                declined: false,
            })][..]
        )
    );
    assert_eq!(timeline.stamp(1), 3);
}

#[test]
fn questions_recorded_before_their_call_keep_the_call_out() {
    let mut timeline = Timeline::default();
    for entry in [
        answered(1, Some("toolu_1")),
        asked(2, "toolu_1"),
        result(3, "toolu_1"),
    ] {
        timeline.apply(Update::Entry { entry });
    }

    assert_eq!(timeline.items().len(), 1);
    assert!(matches!(timeline.items()[0], Item::Questions(_)));
}

#[test]
fn a_withdrawn_question_keeps_its_tool_row() {
    let mut timeline = Timeline::default();
    timeline.apply(Update::Entry {
        entry: asked(1, "toolu_1"),
    });
    timeline.apply(Update::Entry {
        entry: result(2, "toolu_1"),
    });

    assert!(matches!(&timeline.items()[0], Item::Tool(tool) if tool.result.is_some()));
}

#[test]
fn questions_wait_until_resolved() {
    let prompt = |request: &str| QuestionPrompt {
        request: request.to_owned(),
        questions: Vec::new(),
        agent: None,
    };
    let mut timeline = Timeline::new(
        Vec::new(),
        &TaskState {
            questions: vec![prompt("q1")],
            ..state(None, vec![])
        },
    );
    timeline.apply(Update::QuestionAsked {
        prompt: prompt("q2"),
    });
    timeline.apply(Update::QuestionAsked {
        prompt: prompt("q2"),
    });
    assert!(timeline.waits_for_user());

    timeline.apply(Update::QuestionResolved {
        request: "q1".to_owned(),
        resolution: QuestionResolution::Answered,
    });

    let waiting: Vec<&str> = timeline
        .questions()
        .iter()
        .map(|prompt| prompt.request.as_str())
        .collect();
    assert_eq!(waiting, ["q2"]);
}

#[test]
fn a_call_asking_questions_is_summed_up_by_the_first_question() {
    let call = ToolCall {
        call: "toolu_1".to_owned(),
        tool: "AskUserQuestion".to_owned(),
        input: r#"{"questions": [{"question": "Which format?", "header": "Format"}]}"#.to_owned(),
        result: None,
        agent: None,
    };

    assert_eq!(call.summary(), "Which format?");
}

#[test]
fn a_commands_output_is_its_own_item_not_a_message_from_claude() {
    let mut timeline = Timeline::new(vec![message(1, Author::User, "/mcp")], &state(None, vec![]));

    timeline.apply(Update::Entry {
        entry: entry(
            2,
            EntryKind::CommandOutput {
                command: Some("mcp".to_owned()),
                text: "21 MCP server(s): 18 connected".to_owned(),
            },
        ),
    });
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Completed,
    });

    assert_eq!(
        timeline.items().get(1),
        Some(&Item::CommandOutput {
            command: Some("mcp".to_owned()),
            text: "21 MCP server(s): 18 connected".to_owned(),
        })
    );
    assert_eq!(timeline.items().len(), 2);
}

mod pending;
mod revision;

#[test]
fn the_state_a_subscription_starts_from_says_whose_turn_it_is_and_what_waits() {
    let mut started = state(None, vec![]);
    started.task.status = TaskStatus::Elsewhere {
        machine: "desktop".to_owned(),
        by: None,
    };
    started.held = vec![HeldMessage {
        text: "Waiting".to_owned(),
        attachments: vec!["/scratch/attachments/a.pdf".into()],
    }];

    let mut timeline = Timeline::new(Vec::new(), &started);

    assert_eq!(timeline.elsewhere(), Some("desktop"));
    assert_eq!(timeline.held(), started.held);

    // The task coming back from the other Machine ends both.
    timeline.apply(Update::TaskChanged {
        task: TaskInfo {
            status: TaskStatus::Idle,
            ..started.task.clone()
        },
    });
    assert_eq!(timeline.elsewhere(), None);

    // Reading the history again starts from what the daemon says.
    timeline.reread(Vec::new(), &started);
    assert_eq!(timeline.elsewhere(), Some("desktop"));
}

#[test]
fn a_refusal_for_unmapped_folders_is_remembered_until_the_message_goes_again() {
    let mut timeline = Timeline::default();
    let id = timeline.post("Hello", Vec::new(), 1);

    timeline.refuse_unmapped(id, "Receipts isn't on this Machine.".to_owned());
    assert!(timeline.pending_message(id).unwrap().unmapped);
    assert!(!timeline.is_posting());

    timeline.resend(id).unwrap();
    assert!(!timeline.pending_message(id).unwrap().unmapped);
    assert!(timeline.is_posting());
}

fn ended_prompt(sequence: u64, deleter: Option<&str>, resolution: Resolution) -> Entry {
    entry(
        sequence,
        EntryKind::PermissionAsked {
            call: Some("c1".to_owned()),
            tool: "Bash".to_owned(),
            why: AskReason::PermanentDelete,
            trigger: Some("rm -r old".to_owned()),
            deleter: deleter.map(str::to_owned),
            resolution,
        },
    )
}

#[test]
fn a_prompt_that_ended_is_one_line_with_its_reason_trigger_and_outcome() {
    let timeline = Timeline::new(
        vec![
            message(1, Author::User, "clean up"),
            ended_prompt(2, None, Resolution::Allowed),
            ended_prompt(3, Some("rm"), Resolution::AllowedForTask),
            ended_prompt(4, None, Resolution::Denied),
            ended_prompt(5, None, Resolution::Withdrawn),
        ],
        &state(None, vec![]),
    );

    let lines: Vec<(&str, Option<&str>, String)> = timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Permission(line) => {
                Some((line.sentence(), line.trigger.as_deref(), line.outcome()))
            }
            _ => None,
        })
        .collect();
    let sentence = "This permanently deletes files.";
    assert_eq!(
        lines,
        [
            (sentence, Some("rm -r old"), "Allowed".to_owned()),
            (
                sentence,
                Some("rm -r old"),
                "Allowed \"rm\" for the rest of this Task".to_owned()
            ),
            (sentence, Some("rm -r old"), "Denied".to_owned()),
            (sentence, Some("rm -r old"), "Withdrawn".to_owned()),
        ]
    );
}

#[test]
fn a_prompt_that_ended_is_not_a_notice() {
    let timeline = Timeline::new(
        vec![ended_prompt(1, None, Resolution::Allowed)],
        &state(None, vec![]),
    );

    assert!(
        timeline
            .items()
            .iter()
            .all(|item| !matches!(item, Item::Notice { .. }))
    );
}

/// The text of the notices in `timeline`.
fn notices(timeline: &Timeline) -> Vec<String> {
    timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Notice { text, .. } => Some(text.text().into_owned()),
            _ => None,
        })
        .collect()
}

fn model_back_to_default() -> Vec<Entry> {
    vec![
        entry(1, EntryKind::ModelChanged { model: None }),
        entry(2, EntryKind::ThinkingLevelChanged { level: None }),
    ]
}

#[test]
fn a_claude_code_task_names_claude_codes_default_model() {
    let timeline = Timeline::new(model_back_to_default(), &state(None, vec![]));

    assert_eq!(
        notices(&timeline),
        [
            "Model changed to Claude Code's default.",
            "Thinking level changed to Claude Code's default."
        ]
    );
}

#[test]
fn a_codex_task_names_codexs_default_model() {
    let mut codex = state(None, vec![]);
    codex.task.harness = concierge_core::Harness::Codex;

    let timeline = Timeline::new(model_back_to_default(), &codex);

    assert_eq!(
        notices(&timeline),
        [
            "Model changed to Codex's default.",
            "Thinking level changed to Codex's default."
        ]
    );
}

#[test]
fn a_harness_changed_while_open_names_the_new_harnesss_default_model() {
    let mut codex = state(None, vec![]).task;
    codex.harness = concierge_core::Harness::Codex;
    let mut timeline = Timeline::new(Vec::new(), &state(None, vec![]));

    timeline.apply(Update::TaskChanged { task: codex });
    for entry in model_back_to_default() {
        timeline.apply(Update::Entry { entry });
    }

    assert_eq!(
        notices(&timeline),
        [
            "Model changed to Codex's default.",
            "Thinking level changed to Codex's default."
        ]
    );
}
