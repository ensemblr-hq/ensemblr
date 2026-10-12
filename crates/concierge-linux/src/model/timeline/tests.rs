use concierge_client::{
    AnsweredQuestion, Author, Entry, EntryId, EntryKind, NoticeRemedy, PermissionPrompt,
    QuestionPrompt, QuestionResolution, Resolution, TaskInfo, TaskState, TaskStatus, TurnOutcome,
    Update,
};
use concierge_core::{AccessLevel, ApprovalMode, MachineId, OutputChange, TaskId};

use super::{AnsweredQuestions, Item, Timeline, ToolCall, ToolResult};

const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";
const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

fn entry(sequence: u64, kind: EntryKind) -> Entry {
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

fn message(sequence: u64, author: Author, text: &str) -> Entry {
    entry(
        sequence,
        EntryKind::Message {
            author,
            text: text.to_owned(),
            attachments: Vec::new(),
        },
    )
}

fn state(partial: Option<&str>, prompts: Vec<PermissionPrompt>) -> TaskState {
    TaskState {
        task: TaskInfo {
            id: TASK.parse::<TaskId>().unwrap(),
            title: None,
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
            place: 0,
        },
        last_entry: None,
        partial: partial.map(str::to_owned),
        prompts,
        questions: Vec::new(),
        options: concierge_client::ClaudeOptions::default(),
        context_window: None,
        subagents: Vec::new(),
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
            }),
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
            text: "Stopped.".to_owned(),
            remedy: None
        }]
    );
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
            },
        )],
        &state(None, vec![]),
    );

    assert_eq!(
        timeline.items(),
        [Item::Notice {
            text: "The MCP server \"linear\" didn't start.".to_owned(),
            remedy: Some(remedy),
        }]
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
