//! Responses, updates, entries, Questions, searches and the check of
//! `claude`.

use super::{ClientFrame, RequestId, ServerFrame, Update};
use super::{MACHINE, TASK, project, round_trip, task};
use crate::claude::{ClaudeCheck, ClaudeStatus, SignInMethod, SignInProgress};
use crate::diagnostics::{HarnessCheck, HarnessStatus, SetupCheck};
use crate::question::{
    AnsweredQuestion, Question, QuestionAnswer, QuestionOption, QuestionPrompt, QuestionReply,
    QuestionResolution,
};
use crate::request::Request;
use crate::response::Response;
use crate::search::{SearchHit, SnippetPart};
use crate::task::{
    Author, ContextWindowUsage, Entry, EntryId, EntryKind, TaskInfo, TaskStatus, TurnOutcome,
};
use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, MachineId, OutputChange};
use serde_json::json;

/// A Task in a Project with every field set, whose `claude` failed.
pub(super) fn failed_task_info() -> TaskInfo {
    TaskInfo {
        id: task(),
        title: Some("Hello".to_owned()),
        archived: false,
        pinned: None,
        project: Some(project()),
        folders: vec!["/home/ada/Bank".into()],
        read_only: Vec::new(),
        places: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: vec![Grant::BrowserControl],
        approval_mode: ApprovalMode::Ask,
        model: Some("opus".to_owned()),
        thinking_level: Some(concierge_core::ThinkingLevel::High),
        harness: Harness::Codex,
        harness_missing: true,
        can_change_harness: true,
        status: TaskStatus::Failed {
            message: "claude exited".to_owned(),
        },
        created: 1,
        last_activity: 2,
        place: 7,
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: vec![crate::EnsemblrProjectInfo {
            origin: None,
            id: "4f1c2b7e".to_owned(),
            name: "Website".to_owned(),
        }],
    }
}

#[test]
fn a_task_from_a_daemon_from_before_links_has_no_ensemblr_project_of_its_own() {
    let mut json = serde_json::to_value(failed_task_info()).unwrap();
    assert_eq!(json["ensemblr_projects"][0]["name"], "Website");
    json.as_object_mut().unwrap().remove("ensemblr_projects");

    let read: TaskInfo = serde_json::from_value(json).unwrap();

    assert_eq!(read.ensemblr_projects, []);
}

#[test]
fn a_task_from_before_harnesses_runs_on_claude_code_and_is_not_missing_its_harness() {
    let mut json = serde_json::to_value(failed_task_info()).unwrap();
    assert_eq!(json["harness"], "codex");
    assert_eq!(json["harness_missing"], true);
    let fields = json.as_object_mut().unwrap();
    fields.remove("harness");
    fields.remove("harness_missing");

    let read: TaskInfo = serde_json::from_value(json).unwrap();

    assert_eq!(read.harness, Harness::ClaudeCode);
    assert!(!read.harness_missing);
}

#[test]
fn a_task_from_a_daemon_that_cant_change_its_harness_keeps_it() {
    let mut json = serde_json::to_value(failed_task_info()).unwrap();
    assert_eq!(json["can_change_harness"], true);
    json.as_object_mut().unwrap().remove("can_change_harness");

    let read: TaskInfo = serde_json::from_value(json).unwrap();

    assert!(!read.can_change_harness);
}

#[test]
fn updates_survive_the_wire() {
    let info = failed_task_info();
    let entry = |sequence, kind| Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence,
        },
        at: 3,
        kind,
        subagent: None,
    };
    let updates = [
        Update::Entry {
            entry: entry(
                9,
                EntryKind::Message {
                    author: Author::Claude,
                    text: "Hi".to_owned(),
                    attachments: Vec::new(),
                    mentions: Vec::new(),
                    sender: None,
                },
            ),
        },
        Update::Entry {
            entry: entry(
                10,
                EntryKind::Output {
                    path: "/home/ada/report.md".into(),
                    change: OutputChange::Changed,
                    work_file: true,
                },
            ),
        },
        Update::Entry {
            entry: entry(
                11,
                EntryKind::Notice {
                    text: "MCP server notes did not start".to_owned(),
                    remedy: None,
                },
            ),
        },
        Update::Entry {
            entry: entry(
                12,
                EntryKind::CommandOutput {
                    command: Some("mcp".to_owned()),
                    text: "21 MCP server(s): 18 connected".to_owned(),
                },
            ),
        },
        Update::Entry {
            entry: entry(
                13,
                EntryKind::CommandOutput {
                    command: None,
                    text: "Usage: 12%".to_owned(),
                },
            ),
        },
        Update::Text {
            delta: "Hi".to_owned(),
        },
        Update::TurnFinished {
            outcome: TurnOutcome::Interrupted,
        },
        Update::TaskChanged { task: info },
        Update::TaskDeleted { task: task() },
        Update::ContextWindowChanged {
            context_window: Some(ContextWindowUsage {
                used: 714_800,
                window: 1_000_000,
            }),
        },
        Update::ContextWindowChanged {
            context_window: None,
        },
    ];
    for update in updates {
        round_trip(&ServerFrame::Update {
            subscription: RequestId(2),
            update,
        });
    }
}

#[test]
fn a_subagents_entries_and_which_subagents_run_survive_the_wire() {
    let call = Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence: 8,
        },
        at: 3,
        kind: EntryKind::ToolCall {
            call: "toolu_read".to_owned(),
            tool: "Read".to_owned(),
            input: r#"{"file_path":"/home/ada/a.txt"}"#.to_owned(),
        },
        subagent: Some("toolu_agent".to_owned()),
    };
    for update in [
        Update::Entry { entry: call },
        Update::SubagentsChanged {
            running: vec!["toolu_agent".to_owned(), "toolu_other".to_owned()],
        },
        Update::SubagentsChanged {
            running: Vec::new(),
        },
    ] {
        round_trip(&ServerFrame::Update {
            subscription: RequestId(2),
            update,
        });
    }
}

#[test]
fn an_entry_names_its_subagent_only_when_it_has_one() {
    let own = Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence: 1,
        },
        at: 1,
        kind: EntryKind::Created,
        subagent: None,
    };
    let subagents = Entry {
        subagent: Some("toolu_agent".to_owned()),
        ..own.clone()
    };

    assert!(round_trip(&own).get("subagent").is_none());
    assert_eq!(round_trip(&subagents)["subagent"], json!("toolu_agent"));
    let older: Entry = serde_json::from_value(json!({
        "id": {"machine": MACHINE, "sequence": 1},
        "at": 1,
        "kind": {"type": "created"}
    }))
    .unwrap();
    assert_eq!(older, own);
}

#[test]
fn a_tool_result_says_whether_it_was_refused_and_an_older_one_reads_as_not() {
    let refused = EntryKind::ToolResult {
        call: "toolu_write".to_owned(),
        output: "The user refused to let Claude use this tool.".to_owned(),
        failed: true,
        refused: true,
    };

    assert_eq!(round_trip(&refused)["refused"], json!(true));
    let older: EntryKind = serde_json::from_value(json!({
        "type": "tool_result",
        "call": "toolu_read",
        "output": "No such file",
        "failed": true
    }))
    .unwrap();
    assert_eq!(
        older,
        EntryKind::ToolResult {
            call: "toolu_read".to_owned(),
            output: "No such file".to_owned(),
            failed: true,
            refused: false,
        }
    );
}

#[test]
fn questions_their_answers_and_their_history_survive_the_wire() {
    for request in [
        Request::AnswerQuestion {
            task: task(),
            request: "q1".to_owned(),
            answer: QuestionAnswer::Answered {
                replies: vec![QuestionReply {
                    picked: vec!["Summary".to_owned()],
                    other: None,
                    notes: Some("keep it short".to_owned()),
                }],
            },
        },
        Request::AnswerQuestion {
            task: task(),
            request: "q2".to_owned(),
            answer: QuestionAnswer::Declined,
        },
    ] {
        round_trip(&ClientFrame {
            id: RequestId(4),
            request,
        });
    }
    let entry = Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence: 12,
        },
        at: 3,
        kind: EntryKind::Questions {
            call: Some("toolu_1".to_owned()),
            questions: vec![AnsweredQuestion {
                header: "Format".to_owned(),
                question: "How should I format it?".to_owned(),
                answer: Some("Summary, Both".to_owned()),
                notes: None,
            }],
            declined: false,
        },
        subagent: None,
    };
    let prompt = QuestionPrompt {
        request: "q1".to_owned(),
        questions: vec![Question {
            question: "How should I format it?".to_owned(),
            header: "Format".to_owned(),
            multi_select: true,
            options: vec![QuestionOption {
                label: "Summary (Recommended)".to_owned(),
                description: "Brief".to_owned(),
                preview: Some("```\n# Title\n```".to_owned()),
                recommended: true,
            }],
        }],
    };
    for update in [
        Update::Entry { entry },
        Update::QuestionAsked { prompt },
        Update::QuestionResolved {
            request: "q1".to_owned(),
            resolution: QuestionResolution::Declined,
        },
        Update::Status {
            status: TaskStatus::AwaitingAnswer,
        },
    ] {
        round_trip(&ServerFrame::Update {
            subscription: RequestId(2),
            update,
        });
    }
}

#[test]
fn search_results_keep_their_shape() {
    let results = Response::SearchResults {
        hits: vec![SearchHit {
            task: task(),
            entry: EntryId {
                machine: MACHINE.parse::<MachineId>().unwrap(),
                sequence: 4,
            },
            at: 7,
            snippet: vec![
                SnippetPart::Text("the ".to_owned()),
                SnippetPart::Match("invoice".to_owned()),
            ],
        }],
    };

    assert_eq!(
        round_trip(&results),
        json!({
            "type": "search_results",
            "hits": [{
                "task": TASK,
                "entry": {"machine": MACHINE, "sequence": 4},
                "at": 7,
                "snippet": [
                    {"type": "text", "text": "the "},
                    {"type": "match", "text": "invoice"},
                ],
            }],
        })
    );
}

#[test]
fn the_setup_check_names_each_harness_state() {
    let unknown = Response::Setup {
        check: Box::new(SetupCheck {
            claude: ClaudeCheck {
                status: ClaudeStatus::Unknown {
                    message: "it timed out".to_owned(),
                },
                program: None,
                version: None,
                oldest_supported: "2.1.290".to_owned(),
                outdated: false,
                account: None,
                sign_in: Some(SignInProgress::Waiting {
                    method: SignInMethod::Subscription,
                    lines: Vec::new(),
                }),
                fixes: crate::Fixes::default(),
                restarting: false,
            },
            harnesses: vec![HarnessCheck {
                harness: Harness::Codex,
                status: HarnessStatus::Missing,
                program: None,
                version: None,
                oldest_supported: "0.163.0".to_owned(),
                outdated: false,
                sign_in: None,
                fixes: crate::Fixes::default(),
                restarting: true,
            }],
        }),
    };

    let json = round_trip(&unknown);

    assert_eq!(json["type"], json!("setup"));
    assert_eq!(
        json["check"]["claude"]["status"],
        json!({"state": "unknown", "message": "it timed out"})
    );
    assert_eq!(
        json["check"]["claude"]["sign_in"],
        json!({"state": "waiting", "method": "subscription", "lines": []})
    );
    assert_eq!(json["check"]["harnesses"][0]["restarting"], json!(true));
}
