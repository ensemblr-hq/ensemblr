//! The normalizer on events built by hand in the order the fake makes
//! them (phase 5 contract, part A's table), which is Claude Code's; then
//! on each Harness's recordings (`drivers`) and its failures (`failures`).

mod drivers;
mod failures;
mod notices;

use ensemblr_core::terminal::Redactor;
use ensemblr_core::timeline::{
    BACKGROUND_OUTPUT_MAX, BackgroundPhase, EntryKind, KeptRun, SubagentOutcome, TOOL_OUTPUT_MAX,
    TaskItem, TaskStatus, TurnFailure,
};
use ensemblr_harness::build::{self, Ending};
use ensemblr_harness::{
    AssistantError, AssistantMessage, Background, BackgroundEnded, BackgroundKind,
    BackgroundOutcome, BackgroundOutput, BackgroundStarted, ContentBlock, Delta, Event, Init,
    Message, PermissionRequest, PermissionRequestId, RateLimit, StreamEvent, UserContent,
    UserMessage,
};
use ensemblr_protocol::{LiveKind, SessionState};
use serde_json::{Map, Value, json};

use super::{Change, Normalizer, background_end, kept_output};

const SESSION: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70";

fn run(normalizer: &mut Normalizer, events: Vec<Event>) -> Vec<Change> {
    let mut out = Vec::new();
    for event in events {
        normalizer.normalize(event, &mut out);
    }
    out
}

fn partial(event: StreamEvent) -> Event {
    build::partial(SESSION, event)
}

/// Part of a Subagent's stream.
fn subagent_partial(event: StreamEvent) -> Event {
    let Event::Partial(mut partial) = partial(event) else {
        unreachable!("build::partial makes a partial")
    };
    partial.parent_tool_use_id = Some("call-3".to_owned());
    Event::Partial(partial)
}

fn message_start() -> Event {
    partial(StreamEvent::MessageStart {
        message: message(Vec::new()),
        extra: Map::new(),
    })
}

fn block_start(index: usize, content_block: ContentBlock) -> Event {
    partial(StreamEvent::ContentBlockStart {
        index,
        content_block,
        extra: Map::new(),
    })
}

fn delta(index: usize, delta: Delta) -> Event {
    partial(StreamEvent::ContentBlockDelta {
        index,
        delta,
        extra: Map::new(),
    })
}

fn text_delta(index: usize, text: &str) -> Event {
    delta(
        index,
        Delta::Text {
            text: text.to_owned(),
            extra: Map::new(),
        },
    )
}

fn block_stop(index: usize) -> Event {
    partial(StreamEvent::ContentBlockStop {
        index,
        extra: Map::new(),
    })
}

fn message(content: Vec<ContentBlock>) -> Message {
    Message {
        id: "msg-1".to_owned(),
        model: "e2e".to_owned(),
        content,
        stop_reason: None,
        extra: Map::new(),
    }
}

fn assistant(content: Vec<ContentBlock>, parent: Option<&str>) -> Event {
    Event::Assistant(AssistantMessage {
        message: message(content),
        parent_tool_use_id: parent.map(str::to_owned),
        session_id: SESSION.to_owned(),
        error: None,
        extra: Map::new(),
    })
}

/// The answer a Harness writes in place of the model's when `error` ends
/// the turn, as Claude Code's `<synthetic>` messages.
fn failing(error: AssistantError, text: &str) -> Event {
    let Event::Assistant(mut message) = assistant(vec![ContentBlock::text(text)], None) else {
        unreachable!("assistant makes an assistant message")
    };
    message.message.model = "<synthetic>".to_owned();
    message.error = Some(error);
    Event::Assistant(message)
}

fn tool_use(call: &str, tool: &str, input: Value) -> ContentBlock {
    ContentBlock::ToolUse {
        id: call.to_owned(),
        name: tool.to_owned(),
        input,
        extra: Map::new(),
    }
}

fn tool_result(call: &str, content: Value, parent: Option<&str>, result: Option<Value>) -> Event {
    Event::User(UserMessage {
        message: UserContent {
            content: vec![ContentBlock::ToolResult {
                tool_use_id: call.to_owned(),
                content,
                is_error: false,
                extra: Map::new(),
            }],
            extra: Map::new(),
        },
        parent_tool_use_id: parent.map(str::to_owned),
        session_id: SESSION.to_owned(),
        tool_use_result: result,
        extra: Map::new(),
    })
}

fn init() -> Event {
    Event::Init(Init {
        session_id: SESSION.to_owned(),
        cwd: "/tmp".to_owned(),
        model: "e2e".to_owned(),
        permission_mode: "default".to_owned(),
        claude_code_version: String::new(),
        tools: Vec::new(),
        mcp_servers: Vec::new(),
        slash_commands: Vec::new(),
        extra: Map::new(),
    })
}

fn result(completed: bool) -> Event {
    build::result(
        SESSION,
        Ending {
            completed,
            error: None,
            text: None,
            duration_ms: 0,
            model: "e2e",
            window: None,
        },
    )
}

fn entry(kind: EntryKind, parent: Option<&str>, completes: Option<u32>) -> Change {
    Change::Entry {
        kind,
        parent_call: parent.map(str::to_owned),
        completes,
    }
}

fn append(block: u32, text: &str) -> Change {
    Change::Append {
        block,
        text: text.to_owned(),
    }
}

#[test]
fn streamed_blocks_are_live_until_their_message_ends_them() {
    let mut normalizer = Normalizer::default();
    let thinking = || ContentBlock::Thinking {
        thinking: String::new(),
        extra: Map::new(),
    };

    let changes = run(
        &mut normalizer,
        vec![
            build::replay(SESSION, "go"),
            init(),
            message_start(),
            block_start(0, thinking()),
            delta(
                0,
                Delta::Thinking {
                    thinking: "Hm.".to_owned(),
                    extra: Map::new(),
                },
            ),
            delta(
                0,
                Delta::Signature {
                    signature: "sig".to_owned(),
                    extra: Map::new(),
                },
            ),
            assistant(
                vec![ContentBlock::Thinking {
                    thinking: "Hm.".to_owned(),
                    extra: Map::new(),
                }],
                None,
            ),
            block_stop(0),
            block_start(1, ContentBlock::text("")),
            text_delta(1, "I'll "),
            text_delta(1, "read."),
            assistant(vec![ContentBlock::text("I'll read.")], None),
            block_stop(1),
            // The next message numbers its blocks after these.
            message_start(),
            block_start(0, ContentBlock::text("")),
            text_delta(0, "Done."),
            assistant(vec![ContentBlock::text("Done.")], None),
            result(true),
        ],
    );

    assert_eq!(
        changes,
        [
            // The prompt's kept replay: the Session resumes from now on.
            Change::Kept { branch_point: None },
            Change::State(SessionState::Running),
            Change::Offered {
                model: Some("e2e".to_owned()),
                tools: None,
                mcp_servers: None,
            },
            Change::Begin {
                block: 0,
                kind: LiveKind::Thinking
            },
            append(0, "Hm."),
            entry(
                EntryKind::Thinking {
                    text: "Hm.".to_owned(),
                    incomplete: false,
                },
                None,
                Some(0)
            ),
            Change::Begin {
                block: 1,
                kind: LiveKind::Text
            },
            append(1, "I'll "),
            append(1, "read."),
            entry(
                EntryKind::Text {
                    text: "I'll read.".to_owned(),
                    incomplete: false,
                },
                None,
                Some(1)
            ),
            Change::Begin {
                block: 2,
                kind: LiveKind::Text
            },
            append(2, "Done."),
            entry(
                EntryKind::Text {
                    text: "Done.".to_owned(),
                    incomplete: false,
                },
                None,
                Some(2)
            ),
            Change::State(SessionState::Idle),
        ]
    );
}

#[test]
fn a_kept_replay_says_so_with_its_branch_point_and_an_untaken_one_says_nothing() {
    let mut normalizer = Normalizer::default();
    let mut kept = build::replay(SESSION, "go");
    if let Event::User(message) = &mut kept {
        message.extra.insert(
            ensemblr_harness::BRANCH_POINT.to_owned(),
            json!("msg-uuid-7"),
        );
    }

    let changes = run(
        &mut normalizer,
        vec![kept, build::untaken_replay(SESSION, "again")],
    );

    assert_eq!(
        changes,
        [Change::Kept {
            branch_point: Some("msg-uuid-7".to_owned())
        }]
    );
}

#[test]
fn a_result_that_names_where_the_turn_left_the_conversation_keeps_it() {
    let mut normalizer = Normalizer::default();
    let mut ended = result(true);
    if let Event::Result(result) = &mut ended {
        result.extra.insert(
            ensemblr_harness::BRANCH_POINT.to_owned(),
            json!("msg-uuid-9"),
        );
    }

    let changes = run(&mut normalizer, vec![ended, result(true)]);

    let tails: Vec<&Change> = changes
        .iter()
        .filter(|change| matches!(change, Change::Tail { .. }))
        .collect();
    assert_eq!(
        tails,
        [&Change::Tail {
            point: "msg-uuid-9".to_owned()
        }]
    );
}

#[test]
fn a_tool_call_streams_its_input_then_ends_with_its_result() {
    let mut normalizer = Normalizer::default();
    let input = json!({"file_path": "src/lib.rs"});

    let changes = run(
        &mut normalizer,
        vec![
            message_start(),
            block_start(0, tool_use("call-1", "Read", json!({}))),
            delta(
                0,
                Delta::InputJson {
                    partial_json: "{\"file_path\":".to_owned(),
                    extra: Map::new(),
                },
            ),
            assistant(vec![tool_use("call-1", "Read", input.clone())], None),
            block_stop(0),
            tool_result("call-1", json!("pub fn parse() {}"), None, None),
        ],
    );

    assert_eq!(
        changes,
        [
            Change::Begin {
                block: 0,
                kind: LiveKind::ToolInput {
                    call: "call-1".to_owned(),
                    tool: "Read".to_owned()
                }
            },
            append(0, "{\"file_path\":"),
            entry(
                EntryKind::ToolCall {
                    call: "call-1".to_owned(),
                    tool: "Read".to_owned(),
                    input
                },
                None,
                Some(0)
            ),
            entry(
                EntryKind::ToolResult {
                    call: "call-1".to_owned(),
                    output: "pub fn parse() {}".to_owned(),
                    is_error: false,
                    truncated: false
                },
                None,
                None
            ),
        ]
    );
}

#[test]
fn a_todo_write_is_a_tool_call_and_a_task_list() {
    let mut normalizer = Normalizer::default();
    let input = json!({"todos": [{
        "content": "Write the parser",
        "status": "in_progress",
        "activeForm": "Writing the parser",
    }]});

    let changes = run(
        &mut normalizer,
        vec![assistant(
            vec![tool_use("call-2", "TodoWrite", input.clone())],
            None,
        )],
    );

    assert_eq!(
        changes[1],
        entry(
            EntryKind::TaskList {
                items: vec![TaskItem {
                    content: "Write the parser".to_owned(),
                    status: TaskStatus::InProgress,
                    active_form: "Writing the parser".to_owned(),
                }]
            },
            None,
            None
        )
    );
    assert!(
        matches!(&changes[0], Change::Entry { kind: EntryKind::ToolCall { tool, .. }, .. } if tool == "TodoWrite")
    );
}

#[test]
fn a_subagent_starts_works_under_its_call_and_ends() {
    let mut normalizer = Normalizer::default();
    let input = json!({
        "description": "Find the callers",
        "prompt": "Find the callers",
        "subagent_type": "general-purpose",
    });
    let launched = json!({"isAsync": true, "status": "async_launched", "agentId": "a1"});

    let changes = run(
        &mut normalizer,
        vec![
            assistant(vec![tool_use("call-3", "Agent", input)], None),
            tool_result("call-3", json!("launched"), None, Some(launched)),
            Event::Background(Background::Started(BackgroundStarted {
                id: "a1".to_owned(),
                run_id: None,
                call: Some("call-3".to_owned()),
                kind: "local_agent".to_owned(),
                is_backgrounded: Some(true),
                description: "Find the callers".to_owned(),
                extra: Map::new(),
            })),
            subagent_partial(StreamEvent::ContentBlockStart {
                index: 0,
                content_block: ContentBlock::text(""),
                extra: Map::new(),
            }),
            assistant(vec![ContentBlock::text("One caller.")], Some("call-3")),
            tool_result("call-9", json!("x"), Some("call-3"), None),
            Event::Background(Background::Ended(BackgroundEnded {
                id: "a1".to_owned(),
                run_id: None,
                call: Some("call-3".to_owned()),
                outcome: BackgroundOutcome::Completed,
                summary: "One caller.".to_owned(),
                exit_code: None,
                duration_ms: None,
                output: None,
                extra: [("task_type".to_owned(), json!("local_agent"))]
                    .into_iter()
                    .collect(),
            })),
        ],
    );

    let kinds: Vec<_> = changes
        .iter()
        .map(|change| match change {
            Change::Entry {
                kind, parent_call, ..
            } => (kind.code(), parent_call.as_deref()),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        [
            ("tool_call", None),
            ("subagent_started", None),
            ("text", Some("call-3")),
            ("tool_result", Some("call-3")),
            ("subagent_ended", None),
        ]
    );
    assert_eq!(
        changes[4],
        entry(
            EntryKind::SubagentEnded {
                call: "call-3".to_owned(),
                outcome: SubagentOutcome::Completed,
                summary: "One caller.".to_owned()
            },
            None,
            None
        )
    );
}

#[test]
fn a_rate_limit_fails_the_turn_at_its_result_with_the_rejected_reset() {
    let mut normalizer = Normalizer::default();
    let limited = failing(AssistantError::RateLimit, "API Error: Rate limit reached");
    let report = RateLimit {
        status: "rejected".to_owned(),
        resets_at: Some(1_791_472_200_000),
        window: Some("five_hour".to_owned()),
        utilization: Some(1.0),
        extra: Map::new(),
    };
    let failure = TurnFailure::RateLimit {
        resets_at: Some(1_791_472_200_000),
    };

    let changes = run(
        &mut normalizer,
        vec![Event::RateLimit(report), limited, result(false)],
    );

    assert_eq!(
        changes,
        [
            entry(
                EntryKind::Failure {
                    failure,
                    detail: ensemblr_core::FailureDetail::new(
                        ensemblr_core::DetailSource::Provider,
                        "API Error: Rate limit reached",
                        None,
                    ),
                },
                None,
                None
            ),
            Change::State(SessionState::Failed { failure }),
        ]
    );
    // The next turn starts clean.
    assert_eq!(
        run(&mut normalizer, vec![result(true)]),
        [Change::State(SessionState::Idle)]
    );
}

#[test]
fn permission_requests_and_their_withdrawals_are_the_actors() {
    let mut normalizer = Normalizer::default();
    let id = PermissionRequestId::new("perm-1".to_owned());
    let request = PermissionRequest {
        id: id.clone(),
        tool_name: "Bash".to_owned(),
        input: json!({"command": "cargo clean"}),
        tool_use_id: Some("call-1".to_owned()),
        display_name: None,
        description: None,
        decision_reason: None,
        blocked_path: None,
        agent_id: None,
        extra: Map::new(),
    };

    let changes = run(
        &mut normalizer,
        vec![
            Event::PermissionRequest(request),
            Event::PermissionCancelled(id),
        ],
    );

    assert_eq!(changes, []);
}

#[test]
fn an_interrupted_turn_ends_with_a_failure_and_idles() {
    let mut normalizer = Normalizer::default();
    normalizer.interrupting();
    let failure = TurnFailure::Interrupted;

    assert_eq!(
        run(&mut normalizer, vec![result(false)]),
        [
            entry(
                EntryKind::Failure {
                    failure,
                    detail: None,
                },
                None,
                None
            ),
            Change::State(SessionState::Idle)
        ]
    );
    assert_eq!(
        run(&mut normalizer, vec![result(true)]),
        [Change::State(SessionState::Idle)]
    );
}

#[test]
fn a_long_tool_output_is_cut_on_a_character_boundary() {
    let mut normalizer = Normalizer::default();
    // Three-byte characters: the cut can't fall on the limit itself.
    let long = "€".repeat(TOOL_OUTPUT_MAX);

    let changes = run(
        &mut normalizer,
        vec![tool_result("call-1", Value::String(long), None, None)],
    );

    let [
        Change::Entry {
            kind: EntryKind::ToolResult {
                output, truncated, ..
            },
            ..
        },
    ] = &changes[..]
    else {
        panic!("{changes:?}");
    };
    assert!(*truncated);
    assert!(output.len() <= TOOL_OUTPUT_MAX && output.len() > TOOL_OUTPUT_MAX - 3);
    assert!(output.chars().all(|c| c == '€'));
}

#[test]
fn an_image_block_in_a_tool_result_reads_as_its_note() {
    let mut normalizer = Normalizer::default();
    let content = json!([{
        "type": "image",
        "source": { "type": "base64", "media_type": "image/png", "data": "iVBORw0KGgo=" },
    }]);

    let changes = run(
        &mut normalizer,
        vec![tool_result("call-1", content, None, None)],
    );

    let [
        Change::Entry {
            kind: EntryKind::ToolResult { output, .. },
            ..
        },
    ] = &changes[..]
    else {
        panic!("{changes:?}");
    };
    assert_eq!(output, "[an image, image/png]");
}

#[test]
fn a_tool_calls_long_input_strings_are_cut_and_the_rest_kept() {
    let content = "é".repeat(super::TOOL_INPUT_STRING_MAX);
    let mut input = json!({
        "file_path": "/w/generated.rs",
        "content": content,
        "edits": [{ "old_string": content.clone(), "replace_all": true }],
    });

    super::cut_input(&mut input);

    assert_eq!(input["file_path"], "/w/generated.rs");
    assert_eq!(input["edits"][0]["replace_all"], true);
    for cut in [&input["content"], &input["edits"][0]["old_string"]] {
        let cut = cut.as_str().unwrap();
        assert!(cut.len() <= super::TOOL_INPUT_STRING_MAX + '…'.len_utf8());
        assert!(cut.ends_with('…'));
    }
}

/// Checks that an explicit refusal survives a late account limit.
#[test]
fn a_late_limit_does_not_hide_a_terminal_refusal() {
    let Event::Result(mut refused) = result(false) else {
        unreachable!()
    };
    refused.stop_reason = Some("refusal".to_owned());
    let changes = run(
        &mut Normalizer::default(),
        vec![
            assistant(vec![tool_use("call-1", "Read", json!({}))], None),
            Event::Failure(ensemblr_harness::HarnessFailure {
                kind: ensemblr_harness::FailureKind::RateLimit,
                text: Some("Account limit reached".to_owned()),
                http_status: Some(429),
            }),
            Event::Result(refused),
        ],
    );

    assert_eq!(
        changes.last(),
        Some(&Change::State(SessionState::Failed {
            failure: TurnFailure::Refusal,
        }))
    );
}

/// A redactor that knows one secret, `TOKEN`.
fn secrets() -> Redactor {
    Redactor::with(vec![("TOKEN".to_owned(), b"hunter2hunter2".to_vec())])
}

/// The entry of a shell `task`'s end that reported `summary`.
fn shell_end(task: &ensemblr_harness::BackgroundTask, summary: &str, kept: KeptRun) -> EntryKind {
    let ended = BackgroundEnded {
        id: task.id.clone(),
        run_id: None,
        call: None,
        outcome: BackgroundOutcome::Completed,
        summary: summary.to_owned(),
        exit_code: None,
        duration_ms: None,
        output: None,
        extra: Map::new(),
    };
    let row = ensemblr_protocol::BackgroundTaskView {
        task: task.clone(),
        run: "run".to_owned(),
        stop_problem: None,
    };
    let Change::Entry { kind, .. } = background_end(ended, Some(&row), false, kept, &secrets())
    else {
        unreachable!("an end is an entry")
    };
    kind
}

#[test]
fn an_end_drops_a_report_that_repeats_the_name_or_the_command() {
    let task = ensemblr_harness::BackgroundTask {
        run_id: None,
        id: "b1".to_owned(),
        call: None,
        kind: BackgroundKind::Shell,
        description: "Run the suite".to_owned(),
        command: None,
        started_at: None,
        status: ensemblr_harness::BackgroundStatus::Running,
        usage: None,
        last_tool: None,
        summary: None,
        can_stop: true,
        has_output: true,
    };
    let kept = KeptRun {
        command: Some("just test".to_owned()),
        ..KeptRun::default()
    };
    for (said, expected) in [
        ("Run the suite", ""),
        ("just test\n", ""),
        ("stream ended", "stream ended"),
        ("hunter2hunter2 was refused", "[redacted:TOKEN] was refused"),
    ] {
        let kind = shell_end(&task, said, kept.clone());
        assert!(
            matches!(&kind, EntryKind::Background {
                description,
                phase: BackgroundPhase::Ended { summary, kept: Some(run), .. },
                ..
            } if description == "Run the suite" && summary == expected && **run == kept),
            "{kind:?}"
        );
    }
}

#[test]
fn a_kept_output_is_the_end_of_the_plain_text_without_secrets() {
    let redactor = secrets();
    let printed = |text: &str, total_bytes| BackgroundOutput {
        text: text.to_owned(),
        total_bytes,
        truncated: false,
    };

    let kept = kept_output(
        &printed("\u{1b}[31mred\u{1b}[0m hunter2hunter2\n", 30),
        &redactor,
    );
    assert_eq!(kept, Some(printed("red [redacted:TOKEN]\n", 30)));

    let long = format!("start {}é end", "x".repeat(BACKGROUND_OUTPUT_MAX));
    let kept = kept_output(&printed(&long, long.len() as u64), &redactor).unwrap();
    assert!(kept.truncated);
    assert!(kept.text.len() <= BACKGROUND_OUTPUT_MAX);
    assert!(kept.text.ends_with("é end") && !kept.text.contains("start"));

    assert_eq!(
        kept_output(&printed("", 0), &redactor),
        Some(printed("", 0))
    );
    assert_eq!(kept_output(&printed("", 512), &redactor), None);
    assert_eq!(kept_output(&printed("\u{1b}[2J", 4), &redactor), None);
}

#[test]
fn a_kept_output_its_harness_cut_hides_half_a_secret_and_claims_no_total() {
    let redactor = secrets();
    let cut = |text: &str, total_bytes| BackgroundOutput {
        text: text.to_owned(),
        total_bytes,
        truncated: true,
    };

    let kept = kept_output(&cut("er2hunter2", 512), &redactor);
    assert_eq!(kept, Some(cut("[redacted:TOKEN]", 512)));
    let kept = kept_output(&cut("one\ntwo\n", 8), &redactor);
    assert_eq!(kept, Some(cut("one\ntwo\n", 8)));

    let long = "x".repeat(BACKGROUND_OUTPUT_MAX + 1);
    let kept = kept_output(&cut(&long, long.len() as u64), &redactor).unwrap();
    assert_eq!(kept.total_bytes, kept.text.len() as u64);
}
