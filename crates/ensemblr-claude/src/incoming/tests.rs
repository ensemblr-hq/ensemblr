//! Parsing the recordings of live sessions in `tests/fixtures/`, plus the
//! drift the recordings can't show.

use std::collections::BTreeSet;

use ensemblr_harness::{
    AssistantError, AssistantMessage, Background, BackgroundOutcome, CommandOutput, ContentBlock,
    Delta, Event, ResultSubtype, StreamEvent, starts_subagent,
};
use serde_json::{Map, Value, json};

use super::{Incoming, parse_line};

/// A Claude Code 2.1.292 session: a Write approved, a long answer
/// interrupted, a Write refused, and a Write still waiting for permission
/// when the turn was interrupted.
const SESSION: &str = include_str!("../../tests/fixtures/session.jsonl");
/// The same session resumed by id.
const RESUME: &str = include_str!("../../tests/fixtures/resume.jsonl");
/// A session run with no login.
const NOT_LOGGED_IN: &str = include_str!("../../tests/fixtures/not-logged-in.jsonl");
/// A Claude Code 2.1.296 session that started two Subagents at once, which
/// finished after Claude's turn ended.
const SUBAGENTS: &str = include_str!("../../tests/fixtures/subagents.jsonl");
/// A Claude Code 2.1.296 Subagent stopped with `stop_task` while it ran.
const SUBAGENT_STOPPED: &str = include_str!("../../tests/fixtures/subagent-stopped.jsonl");

fn incoming(fixture: &str) -> Vec<Incoming> {
    fixture
        .lines()
        .map(|line| parse_line(line).unwrap())
        .collect()
}

/// The events among the lines of `fixture`, in order.
pub(super) fn events(fixture: &str) -> Vec<Event> {
    incoming(fixture)
        .into_iter()
        .filter_map(|incoming| match incoming {
            Incoming::Event(event) => Some(*event),
            _ => None,
        })
        .collect()
}

/// Parses the frame `value`, which has to be an event.
pub(super) fn parse_event(value: &Value) -> Event {
    match parse_line(&value.to_string()).unwrap() {
        Incoming::Event(event) => *event,
        other => panic!("not an event: {other:?}"),
    }
}

/// A name for what an incoming line is, down to the block or delta it
/// carries.
fn kind(incoming: &Incoming) -> String {
    match incoming {
        Incoming::ControlResponse(_) => "control_response".to_owned(),
        Incoming::ControlRequest(request) => format!("control_request:{}", request.subtype),
        Incoming::Event(event) => event_kind(event),
    }
}

/// The label used to compare an incoming `event` against the test transcript.
/// Returns the fixture label for a parsed Harness event.
fn event_kind(event: &Event) -> String {
    match event {
        Event::Init(_) => "init".to_owned(),
        Event::System(system) => format!("system:{}", system.subtype),
        Event::Assistant(assistant) => {
            format!("assistant:{}", block_kind(&assistant.message.content[0]))
        }
        Event::User(user) => format!("user:{}", block_kind(&user.message.content[0])),
        Event::Partial(partial) => partial_kind(&partial.event),
        Event::Result(result) => format!("result:{:?}", result.subtype),
        Event::Background(Background::Started(_)) => "background:started".to_owned(),
        Event::Background(Background::Ended(_)) => "background:ended".to_owned(),
        Event::Background(Background::Progress { .. }) => "background:progress".to_owned(),
        Event::Background(Background::Updated { .. }) => "background:updated".to_owned(),
        Event::Background(Background::Snapshot(_)) => "background:snapshot".to_owned(),
        Event::Goal(_) => "goal".to_owned(),
        Event::CommandOutput(_) => "command_output".to_owned(),
        Event::PermissionRequest(_) => "permission_request".to_owned(),
        Event::ToolGate(_) => "tool_gate".to_owned(),
        Event::Question(_) => "question".to_owned(),
        Event::PermissionCancelled(_) => "permission_cancelled".to_owned(),
        Event::RateLimit(_) => "rate_limit".to_owned(),
        Event::Failure(_) | Event::Retry(_) | Event::Compaction(_) | Event::Warning(_) => {
            "harness_error".to_owned()
        }
        Event::Unknown(raw) => format!("unknown:{}", raw["type"].as_str().unwrap_or("?")),
    }
}

fn partial_kind(event: &StreamEvent) -> String {
    match event {
        StreamEvent::MessageStart { .. } => "partial:message_start".to_owned(),
        StreamEvent::ContentBlockStart { content_block, .. } => {
            format!("partial:block_start:{}", block_kind(content_block))
        }
        StreamEvent::ContentBlockDelta { delta, .. } => {
            format!("partial:delta:{}", delta_kind(delta))
        }
        StreamEvent::ContentBlockStop { .. } => "partial:block_stop".to_owned(),
        StreamEvent::MessageDelta { .. } => "partial:message_delta".to_owned(),
        StreamEvent::MessageStop { .. } => "partial:message_stop".to_owned(),
        StreamEvent::Other(_) => "partial:other".to_owned(),
    }
}

const fn delta_kind(delta: &Delta) -> &'static str {
    match delta {
        Delta::Text { .. } => "text",
        Delta::InputJson { .. } => "input_json",
        Delta::Thinking { .. } => "thinking",
        Delta::Signature { .. } => "signature",
        Delta::Other(_) => "other",
    }
}

fn block_kind(block: &ContentBlock) -> &'static str {
    match block {
        ContentBlock::Text { .. } => "text",
        ContentBlock::Thinking { .. } => "thinking",
        ContentBlock::ToolUse { .. } => "tool_use",
        ContentBlock::ToolResult { .. } => "tool_result",
        ContentBlock::Other(_) => "other",
    }
}

#[test]
fn every_event_type_of_a_session_with_tool_use_a_permission_prompt_and_an_interrupt_is_typed() {
    let kinds: BTreeSet<String> = [SESSION, RESUME, NOT_LOGGED_IN, SUBAGENTS, SUBAGENT_STOPPED]
        .into_iter()
        .flat_map(incoming)
        .map(|incoming| kind(&incoming))
        .collect();

    for expected in [
        "init",
        "system:status",
        "system:hook_started",
        "system:hook_response",
        "system:commands_changed",
        "system:thinking_tokens",
        "assistant:text",
        "assistant:thinking",
        "assistant:tool_use",
        "user:tool_result",
        "user:text",
        "partial:message_start",
        "partial:block_start:text",
        "partial:block_start:thinking",
        "partial:block_start:tool_use",
        "partial:delta:text",
        "partial:delta:input_json",
        "partial:delta:thinking",
        "partial:delta:signature",
        "partial:block_stop",
        "partial:message_delta",
        "partial:message_stop",
        "result:Success",
        "result:ErrorDuringExecution",
        "permission_request",
        "permission_cancelled",
        "control_response",
        "background:started",
        "background:ended",
        "rate_limit",
    ] {
        assert!(kinds.contains(expected), "no {expected} in {kinds:?}");
    }
    assert!(
        !kinds.iter().any(|kind| kind.starts_with("unknown:")),
        "{kinds:?}"
    );
    assert!(
        !kinds.iter().any(|kind| kind.ends_with(":other")),
        "{kinds:?}"
    );
}

#[test]
fn init_names_the_session_and_its_setup() {
    let Some(Event::Init(init)) = events(SESSION)
        .into_iter()
        .find(|e| matches!(e, Event::Init(_)))
    else {
        panic!("no init");
    };

    assert_eq!(init.session_id, "1bf9d451-7114-4fa4-9584-1abf98fb1539");
    assert_eq!(init.claude_code_version, "2.1.292");
    assert_eq!(init.permission_mode, "default");
    assert_eq!(init.model, "claude-haiku-4-5-20251001");
    assert_eq!(init.cwd, "/home/user/tasks/fixture");
    assert!(init.tools.iter().any(|tool| tool == "Write"));
    assert_eq!(init.mcp_servers[0].name, "example");
    assert_eq!(init.mcp_servers[0].status, "connected");
    assert!(init.extra.contains_key("apiKeySource"));
    assert!(!init.extra.contains_key("type") && !init.extra.contains_key("subtype"));
}

#[test]
fn a_permission_request_carries_the_tool_and_what_claude_wants_to_do_with_it() {
    let Some(Event::PermissionRequest(request)) = events(SESSION)
        .into_iter()
        .find(|e| matches!(e, Event::PermissionRequest(_)))
    else {
        panic!("no permission request");
    };

    assert_eq!(request.tool_name, "Write");
    assert_eq!(
        request.input["file_path"],
        "/home/user/tasks/fixture/note.txt"
    );
    assert_eq!(request.input["content"], "hello from concierge");
    assert_eq!(
        request.tool_use_id.as_deref(),
        Some("toolu_01HSAjV7VQDaNB7KB5KCS87y")
    );
    assert_eq!(request.display_name.as_deref(), Some("Write"));
    assert_eq!(request.description.as_deref(), Some("note.txt"));
    assert!(request.extra.contains_key("permission_suggestions"));
    assert!(!request.extra.contains_key("subtype"));
}

#[test]
fn interrupting_while_permission_is_pending_withdraws_the_request() {
    let events = events(SESSION);
    let cancelled = events
        .iter()
        .find_map(|e| match e {
            Event::PermissionCancelled(id) => Some(id),
            _ => None,
        })
        .unwrap();
    let asked = events
        .iter()
        .find_map(|e| match e {
            Event::PermissionRequest(request) if request.id == *cancelled => Some(request),
            _ => None,
        })
        .unwrap();

    assert_eq!(
        asked.input["file_path"],
        "/home/user/tasks/fixture/held.txt"
    );
}

#[test]
fn every_turn_ends_in_a_result_and_an_interrupted_one_in_an_error() {
    let results: Vec<_> = events(SESSION)
        .into_iter()
        .filter_map(|e| match e {
            Event::Result(result) => Some(result),
            _ => None,
        })
        .collect();

    let outcomes: Vec<_> = results
        .iter()
        .map(|r| (r.subtype.clone(), r.is_error, r.result.as_deref()))
        .collect();
    assert_eq!(
        outcomes,
        [
            (ResultSubtype::Success, false, Some("done")),
            (ResultSubtype::ErrorDuringExecution, true, None),
            (ResultSubtype::Success, false, Some("refused")),
            (ResultSubtype::ErrorDuringExecution, true, None),
        ]
    );
    assert_eq!(results[0].errors, Vec::<String>::new());
    assert_eq!(results[1].errors.len(), 1);
    assert!(
        results
            .iter()
            .all(|r| r.session_id == "1bf9d451-7114-4fa4-9584-1abf98fb1539")
    );
}

#[test]
fn an_interrupt_shows_in_the_conversation() {
    let interrupted = events(SESSION)
        .into_iter()
        .filter(|e| {
            matches!(e, Event::User(user) if user.message.content
                == [ContentBlock::text("[Request interrupted by user]")])
        })
        .count();

    assert_eq!(interrupted, 2);
}

#[test]
fn a_refused_tool_call_comes_back_as_an_error_tool_result() {
    let refused = events(SESSION).into_iter().find_map(|e| match e {
        Event::User(user) => match &user.message.content[..] {
            [
                ContentBlock::ToolResult {
                    content,
                    is_error: true,
                    ..
                },
            ] if content == "The user declined this." => Some(user),
            _ => None,
        },
        _ => None,
    });

    assert!(refused.is_some());
}

#[test]
fn a_tool_calls_streamed_pieces_add_up_to_its_input() {
    let events = events(SESSION);
    let mut streamed = String::new();
    for event in &events {
        if let Event::Partial(partial) = event {
            match &partial.event {
                StreamEvent::ContentBlockDelta {
                    delta:
                        Delta::InputJson {
                            partial_json: piece,
                            ..
                        },
                    ..
                } => streamed.push_str(piece),
                StreamEvent::ContentBlockStop { .. } if !streamed.is_empty() => break,
                _ => {}
            }
        }
    }
    let called = events
        .iter()
        .find_map(|e| match e {
            Event::Assistant(assistant) => match &assistant.message.content[..] {
                [ContentBlock::ToolUse { input, .. }] => Some(input),
                _ => None,
            },
            _ => None,
        })
        .unwrap();

    assert_eq!(&serde_json::from_str::<Value>(&streamed).unwrap(), called);
}

#[test]
fn control_responses_answer_requests_by_id() {
    let responses: Vec<_> = incoming(SESSION)
        .into_iter()
        .filter_map(|incoming| match incoming {
            Incoming::ControlResponse(response) => Some(response),
            _ => None,
        })
        .collect();

    let ids: Vec<_> = responses.iter().map(|r| r.request_id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "concierge-1",
            "concierge-2",
            "concierge-3",
            "concierge-4",
            "concierge-5"
        ]
    );
    assert!(
        responses[0]
            .outcome
            .as_ref()
            .unwrap()
            .get("account")
            .is_some()
    );
    assert_eq!(responses[1].outcome, Ok(json!({"mode": "acceptEdits"})));
    assert_eq!(responses[2].outcome, Ok(json!({"still_queued": []})));
}

#[test]
fn a_resumed_session_continues_the_same_conversation() {
    let events = events(RESUME);
    let Some(Event::Init(init)) = events.iter().find(|e| matches!(e, Event::Init(_))) else {
        panic!("no init");
    };
    let Some(Event::Result(result)) = events.iter().find(|e| matches!(e, Event::Result(_))) else {
        panic!("no result");
    };

    assert_eq!(init.session_id, "1bf9d451-7114-4fa4-9584-1abf98fb1539");
    assert_eq!(result.result.as_deref(), Some("note.txt"));
}

#[test]
fn a_user_who_is_not_logged_in_gets_a_typed_error_not_a_parse_failure() {
    let events = events(NOT_LOGGED_IN);

    let Some(Event::Assistant(assistant)) = events.iter().find(|event| {
        matches!(
            event,
            Event::Assistant(AssistantMessage {
                error: Some(AssistantError::AuthenticationFailed),
                ..
            })
        )
    }) else {
        panic!("nothing says the user isn't logged in");
    };
    assert_eq!(assistant.error, Some(AssistantError::AuthenticationFailed));
    let Some(Event::Result(result)) = events.iter().find(|e| matches!(e, Event::Result(_))) else {
        panic!("no result");
    };
    assert!(result.is_error);
}

#[test]
fn a_message_type_this_crate_does_not_know_is_kept_whole() {
    let raw = json!({"type": "brand_new", "anything": [1, 2]});

    assert_eq!(parse_event(&raw), Event::Unknown(raw));
}

#[test]
fn a_known_type_in_an_unexpected_shape_is_kept_whole() {
    for raw in [
        json!({"type": "result", "is_error": "maybe"}),
        json!({"type": "system", "subtype": "init", "cwd": "/"}),
        json!({"type": "assistant", "message": "not an object"}),
        json!({"type": "control_request", "request": {"subtype": "can_use_tool"}}),
        json!({"type": "control_response", "response": {"subtype": "success"}}),
        json!({"type": "control_cancel_request"}),
    ] {
        assert_eq!(parse_event(&raw), Event::Unknown(raw.clone()), "{raw}");
    }
}

#[test]
fn new_fields_on_a_known_message_are_kept() {
    let raw = json!({
        "type": "assistant",
        "message": {"id": "m", "model": "x", "content": [], "brand_new": true},
        "session_id": "s",
        "added_later": 7,
    });

    let Event::Assistant(assistant) = parse_event(&raw) else {
        panic!("not an assistant message");
    };
    assert_eq!(assistant.extra["added_later"], 7);
    assert_eq!(assistant.message.extra["brand_new"], true);
    assert!(!assistant.extra.contains_key("type"));
}

#[test]
fn unknown_blocks_deltas_and_stream_events_are_kept_whole() {
    let image = json!({"type": "image", "source": {"data": "..."}});
    let Event::Assistant(assistant) = parse_event(&json!({
        "type": "assistant",
        "message": {"content": [image.clone(), {"type": "text", "text": "hi"}]},
    })) else {
        panic!("not an assistant message");
    };
    assert_eq!(
        assistant.message.content,
        [ContentBlock::Other(image), ContentBlock::text("hi")]
    );

    let citation = json!({"type": "citations_delta", "citation": {}});
    let Event::Partial(partial) = parse_event(&json!({
        "type": "stream_event",
        "event": {"type": "content_block_delta", "index": 0, "delta": citation.clone()},
    })) else {
        panic!("not a partial message");
    };
    assert_eq!(
        partial.event,
        StreamEvent::ContentBlockDelta {
            index: 0,
            delta: Delta::Other(citation),
            extra: Map::new(),
        }
    );

    let ping = json!({"type": "ping"});
    let Event::Partial(partial) =
        parse_event(&json!({"type": "stream_event", "event": ping.clone()}))
    else {
        panic!("not a partial message");
    };
    assert_eq!(partial.event, StreamEvent::Other(ping));
}

#[test]
fn a_user_message_written_as_a_string_reads_as_one_text_block() {
    let Event::User(user) = parse_event(&json!({
        "type": "user",
        "message": {"role": "user", "content": "hello"},
    })) else {
        panic!("not a user message");
    };

    assert_eq!(user.message.content, [ContentBlock::text("hello")]);
}

#[test]
fn only_a_user_message_marked_is_replay_reads_as_a_replay() {
    let user = |extra: Value| {
        let mut line = json!({
            "type": "user",
            "message": {"role": "user", "content": [{"type": "text", "text": "hello"}]},
            "parent_tool_use_id": null,
            "session_id": "s-1",
        });
        if let (Some(line), Value::Object(extra)) = (line.as_object_mut(), extra) {
            line.extend(extra);
        }
        let Event::User(user) = parse_event(&line) else {
            panic!("not a user message");
        };
        user
    };

    assert!(user(json!({"isReplay": true, "uuid": "u-1"})).is_replay());
    assert!(!user(json!({"isReplay": false})).is_replay());
    assert!(!user(json!({"isReplay": "true"})).is_replay());
    assert!(!user(json!({})).is_replay());
}

#[test]
fn no_recorded_tool_result_reads_as_a_replay() {
    for fixture in [SESSION, RESUME] {
        for event in events(fixture) {
            if let Event::User(user) = event {
                assert!(!user.is_replay(), "{user:?}");
            }
        }
    }
}

#[test]
fn an_unsupported_control_request_goes_to_the_session_to_turn_down() {
    let line = json!({
        "type": "control_request",
        "request_id": "r-1",
        "request": {"subtype": "elicitation", "message": "?"},
    });

    let Incoming::ControlRequest(request) = parse_line(&line.to_string()).unwrap() else {
        panic!("not sorted as a control request");
    };
    assert_eq!(request.request_id, "r-1");
    assert_eq!(request.subtype, "elicitation");
    assert_eq!(request.raw, line);
}

#[test]
fn a_refused_control_request_carries_the_clis_message() {
    let line = json!({
        "type": "control_response",
        "response": {"subtype": "error", "request_id": "concierge-9", "error": "bad mode"},
    });

    let Incoming::ControlResponse(response) = parse_line(&line.to_string()).unwrap() else {
        panic!("not a control response");
    };
    assert_eq!(response.request_id, "concierge-9");
    assert_eq!(response.outcome, Err("bad mode".to_owned()));
}

#[test]
fn a_line_that_is_not_a_json_object_is_an_error() {
    for line in ["not json", "[1, 2]", "42", ""] {
        assert!(parse_line(line).is_err(), "{line:?}");
    }
}

#[test]
fn a_permission_request_claude_code_garbled_is_turned_down_not_dropped() {
    let line = json!({
        "type": "control_request",
        "request_id": "perm-9",
        "request": {"subtype": "can_use_tool", "input": {}},
    });

    let Incoming::ControlRequest(request) = parse_line(&line.to_string()).unwrap() else {
        panic!("a permission request without a tool name must still get an answer");
    };
    assert_eq!(request.request_id, "perm-9");
    assert_eq!(request.subtype, "can_use_tool");
    assert_eq!(request.raw, line);
}

#[test]
fn a_permission_request_whose_optional_text_changed_type_still_reads() {
    let line = json!({
        "type": "control_request",
        "request_id": "perm-8",
        "request": {
            "subtype": "can_use_tool",
            "tool_name": "Write",
            "input": {},
            "display_name": {"text": "Write"},
            "description": "note.txt",
        },
    });

    let Event::PermissionRequest(request) = parse_event(&line) else {
        panic!("not a permission request");
    };
    assert_eq!(request.display_name, None);
    assert_eq!(request.description.as_deref(), Some("note.txt"));
}

#[test]
fn claude_asking_questions_is_its_own_event() {
    let line = json!({
        "type": "control_request",
        "request_id": "perm-4",
        "request": {
            "subtype": "can_use_tool",
            "tool_name": "AskUserQuestion",
            "input": {"questions": [{
                "question": "Which format?",
                "header": "Format",
                "multiSelect": false,
                "options": [
                    {"label": "Summary", "description": "Brief"},
                    {"label": "Detailed", "description": "Long"}
                ]
            }]},
            "tool_use_id": "toolu_9",
        },
    });

    let Event::Question(request) = parse_event(&line) else {
        panic!("not a question");
    };
    assert_eq!(request.id.as_str(), "perm-4");
    assert_eq!(request.tool_use_id.as_deref(), Some("toolu_9"));
    assert_eq!(request.questions[0].options[1].label, "Detailed");
}

#[test]
fn questions_this_crate_cant_read_go_to_the_user_as_a_permission_request() {
    let line = json!({
        "type": "control_request",
        "request_id": "perm-5",
        "request": {
            "subtype": "can_use_tool",
            "tool_name": "AskUserQuestion",
            "input": {"questions": "Which format?"},
        },
    });

    let Event::PermissionRequest(request) = parse_event(&line) else {
        panic!("not a permission request");
    };
    assert_eq!(request.tool_name, "AskUserQuestion");
}

#[test]
fn fields_inside_blocks_deltas_and_stream_events_are_kept() {
    let events = events(SESSION);
    let thinking_signed = events.iter().any(|e| {
        matches!(e, Event::Assistant(assistant) if matches!(
            &assistant.message.content[..],
            [ContentBlock::Thinking { extra, .. }] if extra.contains_key("signature")
        ))
    });
    let usage_kept = events.iter().any(|e| {
        matches!(e, Event::Partial(partial) if matches!(
            &partial.event,
            StreamEvent::MessageDelta { extra, .. } if extra.contains_key("usage")
        ))
    });

    assert!(thinking_signed, "a thinking block lost its signature");
    assert!(usage_kept, "a message_delta lost its usage");

    let Event::Partial(partial) = parse_event(&json!({
        "type": "stream_event",
        "event": {
            "type": "content_block_delta",
            "index": 1,
            "delta": {"type": "thinking_delta", "thinking": "hm", "estimated_tokens": 3},
            "added_later": true,
        },
    })) else {
        panic!("not a partial message");
    };
    let StreamEvent::ContentBlockDelta {
        delta: Delta::Thinking {
            thinking,
            extra: delta_extra,
        },
        extra,
        ..
    } = partial.event
    else {
        panic!("not a thinking delta");
    };
    assert_eq!(thinking, "hm");
    assert_eq!(delta_extra["estimated_tokens"], 3);
    assert_eq!(extra["added_later"], true);
    assert!(!delta_extra.contains_key("type"));
}

/// What Claude Code 2.1.296 wrote for `/mcp`, after the turn's `init`: no
/// replay of the message, this synthetic answer, then a result.
const MCP_ANSWER: &str = r#"{"type":"assistant","message":{"model":"<synthetic>","role":"assistant","stop_reason":"end_turn","content":[{"type":"text","text":"21 MCP server(s): 18 connected, 1 connecting, 2 not connected, 0 disabled. Use `/mcp` in the terminal for details."}],"usage":{"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}},"parent_tool_use_id":null,"local_command_run":{"command":"mcp","args":""},"local_command_source":"<local-command-stdout>21 MCP server(s): 18 connected, 1 connecting, 2 not connected, 0 disabled. Use `/mcp` in the terminal for details.</local-command-stdout>","session_id":"s-1","uuid":"u-1","timestamp":"2026-10-10T12:00:00.000Z"}"#;
const MCP_RESULT: &str = r#"{"type":"result","subtype":"success","is_error":false,"num_turns":0,"duration_ms":3,"duration_api_ms":0,"total_cost_usd":0,"result":"21 MCP server(s): 18 connected, 1 connecting, 2 not connected, 0 disabled. Use `/mcp` in the terminal for details.","local_command":"mcp","usage":{"input_tokens":0,"output_tokens":0},"session_id":"s-1","uuid":"u-2"}"#;

fn parse_text(line: &str) -> Event {
    parse_event(&serde_json::from_str(line).unwrap())
}

#[test]
fn a_local_commands_synthetic_answer_is_its_output_not_claudes_message() {
    let Event::CommandOutput(output) = parse_text(MCP_ANSWER) else {
        panic!("not a command's output");
    };

    assert_eq!(output.command.as_deref(), Some("mcp"));
    assert!(output.text.starts_with("21 MCP server(s): 18 connected"));
    assert!(output.text.ends_with("in the terminal for details."));
}

#[test]
fn a_local_commands_result_names_the_command() {
    let Event::Result(result) = parse_text(MCP_RESULT) else {
        panic!("not a result");
    };

    assert_eq!(result.local_command.as_deref(), Some("mcp"));
    assert_eq!(result.subtype, ResultSubtype::Success);
    assert!(!result.is_error);
}

#[test]
fn a_models_result_names_no_local_command() {
    for event in events(SESSION) {
        if let Event::Result(result) = event {
            assert_eq!(result.local_command, None);
        }
    }
}

#[test]
fn a_local_command_output_system_message_is_its_output() {
    let event = parse_event(&json!({
        "type": "system",
        "subtype": "local_command_output",
        "content": "Usage: 12%",
        "uuid": "u-3",
        "session_id": "s-1",
    }));

    assert_eq!(
        event,
        Event::CommandOutput(CommandOutput {
            command: None,
            text: "Usage: 12%".to_owned(),
        })
    );
}

#[test]
fn a_local_command_output_without_text_is_an_ordinary_system_message() {
    let Event::System(system) = parse_event(&json!({
        "type": "system",
        "subtype": "local_command_output",
        "content": 7,
        "session_id": "s-1",
    })) else {
        panic!("not a system message");
    };

    assert_eq!(system.subtype, "local_command_output");
    assert_eq!(system.extra["content"], 7);
}

#[test]
fn a_synthetic_answer_without_a_local_command_stays_claudes_message() {
    let event = parse_event(&json!({
        "type": "assistant",
        "message": {
            "model": "<synthetic>",
            "role": "assistant",
            "content": [{"type": "text", "text": "API Error: 529 Overloaded"}],
        },
        "parent_tool_use_id": null,
        "error": "overloaded",
        "session_id": "s-1",
    }));

    let Event::Assistant(assistant) = event else {
        panic!("not an assistant message: {event:?}");
    };
    assert_eq!(assistant.error, Some(AssistantError::Overloaded));
}

#[test]
fn two_subagents_start_beside_the_turn_and_end_after_it_with_their_answers() {
    let events = events(SUBAGENTS);
    let started: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Background(Background::Started(started)) => Some(started),
            _ => None,
        })
        .collect();
    let ended: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Background(Background::Ended(ended)) => Some(ended),
            _ => None,
        })
        .collect();
    let calls: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            Event::Assistant(message) if message.parent_tool_use_id.is_none() => message
                .message
                .content
                .iter()
                .find_map(|block| match block {
                    ContentBlock::ToolUse { id, name, .. } if starts_subagent(name) => {
                        Some(id.as_str())
                    }
                    _ => None,
                }),
            _ => None,
        })
        .collect();

    assert_eq!(calls.len(), 2);
    assert!(started.iter().all(|started| started.is_subagent()));
    assert_eq!(
        started
            .iter()
            .filter_map(|started| started.call.as_deref())
            .collect::<Vec<_>>(),
        calls
    );
    assert_eq!(started[0].description, "Read alpha");
    assert!(
        ended
            .iter()
            .all(|ended| ended.outcome == BackgroundOutcome::Completed)
    );
    assert!(ended[0].summary.contains("alpha"), "{}", ended[0].summary);
    assert_eq!(ended[0].id, started[0].id);
    // The first turn ends while both still run, and each answer starts a
    // turn of its own.
    let first_result = events
        .iter()
        .position(|event| matches!(event, Event::Result(_)))
        .unwrap();
    let first_end = events
        .iter()
        .position(|event| matches!(event, Event::Background(Background::Ended(_))))
        .unwrap();
    assert!(first_result < first_end);
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, Event::Init(_)))
            .count(),
        3
    );
}

#[test]
fn a_subagents_messages_name_the_call_that_started_it() {
    let events = events(SUBAGENTS);
    let agent_calls: BTreeSet<String> = events
        .iter()
        .filter_map(|event| match event {
            Event::Background(Background::Started(started)) => started.call.clone(),
            _ => None,
        })
        .collect();
    let parents: BTreeSet<String> = events
        .iter()
        .filter_map(|event| match event {
            Event::Assistant(message) => message.parent_tool_use_id.clone(),
            Event::User(message) => message.parent_tool_use_id.clone(),
            _ => None,
        })
        .collect();
    let launched: Vec<bool> = events
        .iter()
        .filter_map(|event| match event {
            Event::User(message) if message.parent_tool_use_id.is_none() => {
                Some(message.launched_in_background())
            }
            _ => None,
        })
        .collect();
    let subagent_text = events.iter().any(|event| {
        matches!(event, Event::Assistant(message)
            if message.parent_tool_use_id.is_some()
                && message.message.content.iter().any(|block| matches!(block, ContentBlock::Text { .. })))
    });

    assert_eq!(parents, agent_calls);
    assert!(subagent_text);
    // The user's message replayed, then each Agent call's result, which
    // only says its Subagent went on in the background.
    assert_eq!(launched, [false, true, true]);
}

#[test]
fn a_stopped_subagent_ends_stopped_with_only_its_description() {
    let ended = events(SUBAGENT_STOPPED)
        .into_iter()
        .find_map(|event| match event {
            Event::Background(Background::Ended(ended)) => Some(ended),
            _ => None,
        })
        .unwrap();

    assert_eq!(ended.outcome, BackgroundOutcome::Stopped);
    assert_eq!(ended.summary, "Slow one");
}

/// Missing tool-use IDs still produce task-level lifecycle events.
#[test]
fn background_news_without_a_call_retains_the_task_id() {
    let start = parse_event(&json!({
        "type": "system",
        "subtype": "task_started",
        "task_id": "b1",
        "task_type": "local_bash",
        "is_backgrounded": false,
    }));
    let end = parse_event(&json!({
        "type": "system",
        "subtype": "task_notification",
        "task_id": "b1",
        "status": "completed",
    }));

    assert!(matches!(start, Event::Background(Background::Started(task))
        if task.id == "b1" && task.call.is_none() && task.is_backgrounded == Some(false)));
    assert!(matches!(end, Event::Background(Background::Ended(task))
        if task.id == "b1" && task.call.is_none()));
}

#[test]
fn an_outcome_the_crate_doesnt_know_keeps_its_name() {
    let event = parse_event(&json!({
        "type": "system",
        "subtype": "task_notification",
        "task_id": "a1",
        "tool_use_id": "toolu_1",
        "status": "paused",
        "summary": "Read alpha",
    }));

    assert!(matches!(
        event,
        Event::Background(Background::Ended(ended))
            if ended.outcome == BackgroundOutcome::Other("paused".to_owned())
    ));
    assert!(starts_subagent("Agent") && starts_subagent("Task") && !starts_subagent("Bash"));
}

#[test]
fn a_subagents_permission_request_names_the_subagent_and_claudes_names_none() {
    // As Claude Code 2.1.296 asks for a background Subagent's Write.
    let subagents = parse_event(&json!({
        "type": "control_request",
        "request_id": "r1",
        "request": {
            "subtype": "can_use_tool",
            "tool_name": "Write",
            "input": {"file_path": "/home/user/made.txt", "content": "made"},
            "tool_use_id": "toolu_w",
            "agent_id": "a0b4ecf9b7d0678fd",
        },
    }));
    let claudes = parse_event(&json!({
        "type": "control_request",
        "request_id": "r2",
        "request": {"subtype": "can_use_tool", "tool_name": "Write", "input": {}},
    }));

    let Event::PermissionRequest(subagents) = subagents else {
        panic!("expected a permission request, got {subagents:?}");
    };
    let Event::PermissionRequest(claudes) = claudes else {
        panic!("expected a permission request, got {claudes:?}");
    };
    assert_eq!(subagents.agent_id.as_deref(), Some("a0b4ecf9b7d0678fd"));
    assert_eq!(claudes.agent_id, None);
}

#[test]
fn only_the_known_error_subtypes_are_errors() {
    let subtypes = [
        ("success", false),
        ("error_during_execution", true),
        ("error_max_turns", true),
        ("error_max_budget_usd", true),
        ("error_something_new", false),
    ];

    for (name, error) in subtypes {
        assert_eq!(
            ResultSubtype::from(name.to_owned()).is_error(),
            error,
            "{name}"
        );
    }
}

#[test]
fn a_rate_limit_event_says_where_the_account_stands_and_when_its_window_resets() {
    let Some(Event::RateLimit(limit)) = events(SESSION)
        .into_iter()
        .find(|e| matches!(e, Event::RateLimit(_)))
    else {
        panic!("no rate limit");
    };

    assert_eq!(limit.status, "allowed_warning");
    assert_eq!(limit.resets_at, Some(1_791_594_000_000));
    assert_eq!(limit.window.as_deref(), Some("seven_day"));
    assert_eq!(limit.utilization, Some(0.88));
    assert_eq!(limit.extra["surpassedThreshold"], 0.75);
    assert!(limit.extra["unifiedWindows"]["five_hour"].is_object());
}

#[test]
fn a_rate_limit_event_without_a_status_stays_raw() {
    let event = parse_event(&json!({"type": "rate_limit_event", "rate_limit_info": {}}));

    assert!(matches!(event, Event::Unknown(_)), "{event:?}");
}
