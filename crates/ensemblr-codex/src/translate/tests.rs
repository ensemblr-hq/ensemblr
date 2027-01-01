//! The recorded turns in `tests/fixtures/` through the translator, checked
//! against the event order the daemon's Task actor relies on.

use ensemblr_base::ThinkingLevel;
use ensemblr_harness::Turns;
use ensemblr_harness::{
    AssistantError, AssistantMessage, ContentBlock, Delta, Event, PermissionDecision,
    PermissionRequest, PermissionRequestId, Reply, StreamEvent, UserMessage,
};
use serde_json::{Value, json};

use super::{Output, Translator};
use crate::gate::TURN;
use crate::wire;

const MODEL: &str = "gpt-6-luna";

/// What one recorded turn came to.
struct Run {
    events: Vec<Event>,
    sent: Vec<Value>,
}

impl Run {
    /// Each event in a word or two, with runs of text deltas as one.
    fn shape(&self) -> Vec<String> {
        let mut shape: Vec<String> = Vec::new();
        for event in &self.events {
            let line = describe(event);
            if line == "delta" && shape.last().is_some_and(|last| last == "delta") {
                continue;
            }
            shape.push(line);
        }
        shape
    }

    /// The answers written back to Codex, without requests.
    fn replies(&self) -> Vec<&Value> {
        self.sent
            .iter()
            .filter(|message| message.get("method").is_none())
            .collect()
    }
}

/// Describes an event for the fixture output assertions.
fn describe(event: &Event) -> String {
    match event {
        Event::Init(_) => "init".to_owned(),
        Event::User(message) => describe_user(message),
        Event::Partial(partial) => match &partial.event {
            StreamEvent::MessageStart { .. } => "message start".to_owned(),
            StreamEvent::ContentBlockStart { .. } => "block start".to_owned(),
            StreamEvent::ContentBlockDelta {
                delta: Delta::Text { .. },
                ..
            } => "delta".to_owned(),
            other => format!("{other:?}"),
        },
        Event::Assistant(message) => {
            let parent = message
                .parent_tool_use_id
                .as_deref()
                .map_or("", |_| "child ");
            let blocks: Vec<String> = message
                .message
                .content
                .iter()
                .map(|block| format!("{parent}{}", describe_block(block)))
                .collect();
            blocks.join(" | ")
        }
        Event::PermissionRequest(request) => format!(
            "ask {} {}",
            request.tool_name,
            request.tool_use_id.as_deref().unwrap_or("-")
        ),
        Event::Question(request) => format!("question {}", request.questions[0].question),
        Event::PermissionCancelled(id) => format!("withdrawn {id}"),
        Event::Failure(failure) => format!("failure {:?}", failure.kind),
        Event::Result(result) => format!("end failed={}", result.is_error),
        other => format!("{other:?}"),
    }
}

fn describe_user(message: &UserMessage) -> String {
    if message.is_replay() {
        let kept = if message.was_kept() { "" } else { "untaken " };
        return match &message.message.content[..] {
            [ContentBlock::Text { text, .. }] => format!("{kept}replay {text}"),
            other => format!("{kept}replay {other:?}"),
        };
    }
    let parent = message
        .parent_tool_use_id
        .as_deref()
        .map_or("", |_| "child ");
    let results: Vec<String> = message
        .message
        .content
        .iter()
        .map(|block| format!("{parent}{}", describe_block(block)))
        .collect();
    results.join(" | ")
}

fn describe_block(block: &ContentBlock) -> String {
    match block {
        ContentBlock::Text { text, .. } => format!("text {text}"),
        ContentBlock::Thinking { .. } => "thinking".to_owned(),
        ContentBlock::ToolUse { id, name, .. } => format!("call {name} {id}"),
        ContentBlock::ToolResult {
            tool_use_id,
            is_error,
            ..
        } => format!("result {tool_use_id} failed={is_error}"),
        ContentBlock::Other(other) => format!("{other:?}"),
    }
}

/// Sends `text`, then feeds the recorded turn `fixture`, answering each
/// permission request and Question with what `decide` says, or leaving it
/// waiting when it says nothing.
fn run(
    fixture: &str,
    text: &str,
    mut decide: impl FnMut(&Event) -> Option<PermissionDecision>,
) -> Run {
    let lines: Vec<&str> = fixture.lines().filter(|line| !line.is_empty()).collect();
    let first: Value = serde_json::from_str(lines[0]).unwrap();
    let thread = first["params"]["threadId"].as_str().unwrap().to_owned();
    let mut translator = Translator::new(
        Some(ThinkingLevel::Low),
        json!({"type": "externalSandbox", "networkAccess": "enabled"}),
    );
    translator.attach(thread, MODEL.to_owned());
    let mut run = Run {
        events: Vec::new(),
        sent: Vec::new(),
    };
    let mut pending = translator.user_message(text);
    let mut lines = lines.into_iter();
    loop {
        if pending.is_empty() {
            let Some(line) = lines.next() else { break };
            pending = translator.incoming(wire::parse(line).unwrap());
        }
        let mut answers = Vec::new();
        for output in pending.drain(..) {
            match output {
                Output::Event(event) => {
                    let asked = match &event {
                        Event::PermissionRequest(request) => Some(request.id.clone()),
                        Event::Question(request) => Some(request.id.clone()),
                        _ => None,
                    };
                    if let (Some(id), Some(decision)) = (asked, decide(&event)) {
                        answers.extend(translator.answer(&id, &decision).unwrap());
                    }
                    run.events.push(event);
                }
                Output::Send(message) => run.sent.push(message),
            }
        }
        pending = answers;
    }
    run
}

#[test]
fn a_plain_reply_replays_streams_answers_and_ends_with_the_context_window() {
    let run = run(
        include_str!("../../tests/fixtures/plain.jsonl"),
        "Reply with the single word: hi",
        |_| Some(PermissionDecision::allow()),
    );

    assert_eq!(
        run.shape(),
        [
            "init",
            "replay Reply with the single word: hi",
            "message start",
            "block start",
            "delta",
            "text hi",
            "end failed=false",
        ]
    );
    let start = &run.sent[0];
    assert_eq!(start["method"], "turn/start");
    assert_eq!(start["params"]["effort"], "low");
    assert_eq!(start["params"]["model"], MODEL);
    assert_eq!(start["params"]["approvalPolicy"], "untrusted");
    assert_eq!(start["params"]["sandboxPolicy"]["type"], "externalSandbox");
    assert_eq!(
        start["params"]["input"],
        json!([{"type": "text", "text": "Reply with the single word: hi", "text_elements": []}])
    );

    let Some(Event::Assistant(answer)) = run.events.get(5) else {
        panic!("{:?}", run.events.get(5))
    };
    assert_eq!(answer.message.model, MODEL);
    assert_eq!(answer.context_window_used(), Some(13_584));
    // The answer states Codex's window, so the meter reads it mid-turn.
    assert_eq!(answer.context_window(), Some(258_400));
    let Some(Event::Result(result)) = run.events.last() else {
        panic!("no result")
    };
    assert_eq!(result.context_window(MODEL), Some(258_400));
    assert_eq!(result.result.as_deref(), Some("hi"));
}

#[test]
fn a_command_is_called_before_it_is_asked_about_and_answered_after() {
    let run = run(
        include_str!("../../tests/fixtures/command.jsonl"),
        "Run the shell command `ls` and tell me what you see",
        |_| Some(PermissionDecision::allow()),
    );

    let call = "exec-ead1b9af-d7bc-4678-b6da-dabafffaba1e";
    let shape = run.shape();
    let asked = shape
        .iter()
        .position(|line| *line == format!("ask Bash {call}"));
    let called = shape
        .iter()
        .position(|line| *line == format!("call Bash {call}"));
    let answered = shape
        .iter()
        .position(|line| *line == format!("result {call} failed=false"));
    assert!(called < asked && asked < answered, "{shape:#?}");
    assert!(asked.is_some());
    assert_eq!(shape.last().map(String::as_str), Some("end failed=false"));

    let Some(Event::PermissionRequest(request)) = run
        .events
        .iter()
        .find(|event| matches!(event, Event::PermissionRequest(_)))
    else {
        unreachable!()
    };
    // The login shell Codex wraps it in is gone, as Claude Code's `Bash`
    // has it.
    assert_eq!(request.input, json!({"command": "ls"}));
    assert_eq!(
        run.replies(),
        [&json!({"id": 0, "result": {"decision": "accept"}})]
    );
}

#[test]
fn a_file_change_is_an_edit_of_each_file_it_changes() {
    let run = run(
        include_str!("../../tests/fixtures/file_change.jsonl"),
        "Use apply_patch to add a line world to note.txt",
        |_| Some(PermissionDecision::allow()),
    );

    let call = "exec-b6b2f1db-b053-4529-aef0-b20d55ea558f";
    let shape = run.shape();
    let expected = [
        format!("call Edit {call}"),
        format!("ask Edit {call}"),
        format!("result {call} failed=false"),
    ];
    assert_in_order(&shape, &expected);
    let edit = run.events.iter().find_map(|event| match event {
        Event::Assistant(message) => message
            .message
            .content
            .iter()
            .find_map(|block| match block {
                ContentBlock::ToolUse { name, input, .. } if name == "Edit" => Some(input.clone()),
                _ => None,
            }),
        _ => None,
    });
    assert_eq!(
        edit.unwrap()["file_path"],
        "/private/tmp/codex-recordings/work/note.txt"
    );
    assert_eq!(
        run.replies(),
        [&json!({"id": 0, "result": {"decision": "accept"}})]
    );
}

#[test]
fn a_patch_of_many_files_asks_about_each_and_one_no_declines_it() {
    let mut translator = translator();
    translator.user_message("tidy up");
    let item = json!({"type": "fileChange", "id": "patch", "status": "inProgress", "changes": [
        {"path": "/w/new.md", "kind": {"type": "add"}, "diff": "hello\n"},
        {"path": "/w/old's.md", "kind": {"type": "delete"}, "diff": ""},
    ]});
    let started = translator.incoming(
        wire::parse(
            &json!({"method": "item/started",
        "params": {"threadId": THREAD, "turnId": "t", "item": item}})
            .to_string(),
        )
        .unwrap(),
    );
    let [Output::Event(Event::Assistant(call))] = &started[..] else {
        panic!("{started:?}")
    };
    let calls: Vec<(&str, &str, &Value)> = call
        .message
        .content
        .iter()
        .filter_map(|block| match block {
            ContentBlock::ToolUse {
                id, name, input, ..
            } => Some((id.as_str(), name.as_str(), input)),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 2);
    assert_eq!((calls[0].0, calls[0].1), ("patch:0", "Write"));
    assert_eq!(calls[0].2["file_path"], "/w/new.md");
    assert_eq!((calls[1].0, calls[1].1), ("patch:1", "Bash"));
    assert_eq!(calls[1].2["command"], r#"rm -- '/w/old'"'"'s.md'"#);

    let asked = translator.incoming(
        wire::parse(
            &json!({"id": 7, "method": "item/fileChange/requestApproval",
        "params": {"threadId": THREAD, "turnId": "t", "itemId": "patch"}})
            .to_string(),
        )
        .unwrap(),
    );
    let ids: Vec<_> = asked
        .iter()
        .filter_map(|output| match output {
            Output::Event(Event::PermissionRequest(request)) => Some(request.id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(ids.len(), 2);

    assert_eq!(
        translator
            .answer(&ids[0], &PermissionDecision::allow())
            .unwrap(),
        []
    );
    let denied = translator
        .answer(&ids[1], &PermissionDecision::deny("no deletes"))
        .unwrap();
    assert_eq!(
        denied,
        [Output::Send(
            json!({"id": 7, "result": {"decision": "decline"}})
        )]
    );
    assert!(
        translator
            .answer(&ids[1], &PermissionDecision::allow())
            .is_err()
    );
}

/// Codex's retries along the way are no failure of their own.
#[test]
fn a_turn_codex_fails_for_a_missing_sign_in_says_so_and_ends_failed() {
    let run = run(
        include_str!("../../tests/fixtures/failed.jsonl"),
        "Reply with the single word: hi",
        |_| Some(PermissionDecision::allow()),
    );

    assert_eq!(
        run.shape()[..2],
        ["init", "replay Reply with the single word: hi"]
    );
    let not_signed_in = run.events.iter().any(|event| {
        matches!(
            event,
            Event::Assistant(AssistantMessage {
                error: Some(AssistantError::AuthenticationFailed),
                ..
            })
        )
    });
    assert!(not_signed_in, "{:#?}", run.shape());
    let Some(Event::Result(result)) = run.events.last() else {
        panic!("no result")
    };
    assert!(result.is_error);
    assert!(result.subtype.is_error());
    assert!(
        result.errors[0].contains("401 Unauthorized"),
        "{:?}",
        result.errors
    );
    let results = run
        .events
        .iter()
        .filter(|event| matches!(event, Event::Result(_)))
        .count();
    assert_eq!(results, 1);
}

#[test]
fn an_interrupted_turn_withdraws_its_question_fails_its_call_and_ends_failed() {
    let run = run(
        include_str!("../../tests/fixtures/interrupt.jsonl"),
        "Run the shell command `sleep 30` and then say done.",
        |_| None,
    );

    let call = "exec-7d977e56-9254-43fc-b2e4-3aa01565e0a4";
    assert_eq!(
        run.shape(),
        [
            "init".to_owned(),
            "replay Run the shell command `sleep 30` and then say done.".to_owned(),
            format!("call Bash {call}"),
            format!("ask Bash {call}"),
            "withdrawn codex-0".to_owned(),
            format!("result {call} failed=true"),
            "failure Cancelled { by_hook: false }".to_owned(),
            "end failed=true".to_owned(),
        ]
    );
    let Some(Event::PermissionRequest(request)) = run.events.get(3) else {
        unreachable!()
    };
    assert_eq!(request.input, json!({"command": "sleep 30"}));
}

#[test]
fn a_question_is_asked_and_its_answer_goes_back_under_codexs_id() {
    let mut asked = None;
    let run = run(
        include_str!("../../tests/fixtures/question.jsonl"),
        "Ask me which colour I prefer.",
        |event| {
            let Event::Question(request) = event else {
                return None;
            };
            asked = Some(request.clone());
            let reply = Reply {
                picked: vec!["Blue".to_owned()],
                ..Reply::default()
            };
            Some(request.answer(&[reply]).unwrap().decision)
        },
    );

    let asked = asked.unwrap();
    assert_eq!(asked.questions[0].question, "Which colour do you prefer?");
    assert_eq!(asked.questions[0].header, "Colour");
    let labels: Vec<&str> = asked.questions[0]
        .options
        .iter()
        .map(|option| option.label.as_str())
        .collect();
    assert_eq!(labels, ["Red", "Blue"]);
    let call = "call_02f0554429524ef095a9c2831ae8c5a6";
    let shape = run.shape();
    assert_eq!(
        shape[2..5],
        [
            format!("call AskUserQuestion {call}"),
            "question Which colour do you prefer?".to_owned(),
            format!("result {call} failed=false"),
        ]
    );
    assert_eq!(
        run.replies(),
        [&json!({"id": 0, "result": {"answers": {"colour": {"answers": ["Blue"]}}}})]
    );
}

#[test]
fn two_questions_of_the_same_text_are_turned_down_unasked() {
    let fixture = include_str!("../../tests/fixtures/question.jsonl").replace(
        r#""questions": ["#,
        r#""questions": [{"id": "build", "header": "Build", "question": "Which colour do you prefer?", "options": []}, "#,
    );
    let mut asked = false;
    let run = run(&fixture, "Ask me which colour I prefer.", |event| {
        asked |= matches!(event, Event::Question(_));
        None
    });

    assert!(!asked);
    assert_eq!(
        run.replies()[0],
        &json!({"id": 0, "result": {"answers": {}}})
    );
}

#[test]
fn a_subagent_is_an_agent_call_its_thread_answers_under() {
    let run = run(
        include_str!("../../tests/fixtures/subagent.jsonl"),
        "Spawn one sub-agent that replies pong.",
        |_| Some(PermissionDecision::allow()),
    );

    let call = "call_35a65467c52a497cbc25eb8b326c586d";
    let shape = run.shape();
    let expected = [
        format!("call Agent {call}"),
        "child text pong".to_owned(),
        format!("result {call} failed=false"),
        "text pong".to_owned(),
        "end failed=false".to_owned(),
    ];
    assert_in_order(&shape, &expected);
    assert_eq!(shape.iter().filter(|line| *line == "init").count(), 1);
    let result = run.events.iter().find_map(|event| match event {
        Event::User(message) => message
            .message
            .content
            .iter()
            .find_map(|block| match block {
                ContentBlock::ToolResult {
                    tool_use_id,
                    content,
                    ..
                } if tool_use_id == call => {
                    Some((content.clone(), message.parent_tool_use_id.clone()))
                }
                _ => None,
            }),
        _ => None,
    });
    assert_eq!(result, Some((json!("pong"), None)));
}

/// What the hook of a call in `turn` asks, as the translator hands it on.
fn hooked(translator: &Translator, turn: &str) -> PermissionRequest {
    let mut extra = serde_json::Map::new();
    extra.insert(TURN.to_owned(), turn.into());
    let asked = PermissionRequest {
        id: PermissionRequestId::new("gate-1".to_owned()),
        tool_name: "Bash".to_owned(),
        input: json!({"command": "ls"}),
        tool_use_id: Some("call_7".to_owned()),
        display_name: None,
        description: None,
        decision_reason: None,
        blocked_path: None,
        agent_id: None,
        extra,
    };
    match translator.naming_subagent(Event::ToolGate(asked)) {
        Event::ToolGate(asked) => asked,
        other => panic!("not a hook's any more: {other:?}"),
    }
}

#[test]
fn a_hooks_call_names_the_subagent_whose_turn_it_is_in() {
    let recorded: Vec<Value> = include_str!("../../tests/fixtures/subagent.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let thread = recorded[0]["params"]["threadId"].as_str().unwrap();
    let mut translator = Translator::new(None, json!({}));
    translator.attach(thread.to_owned(), MODEL.to_owned());
    translator.user_message("Spawn one sub-agent that replies pong.");
    let (own, child): (Vec<&Value>, Vec<&Value>) = recorded
        .iter()
        .filter(|message| message["method"] == "turn/started")
        .map(|message| &message["params"])
        .partition(|params| params["threadId"] == thread);
    let turn_of = |params: &Value| params["turn"]["id"].as_str().unwrap().to_owned();
    let (own, child) = (turn_of(own[0]), turn_of(child[0]));
    let mut named = Vec::new();

    for message in &recorded {
        translator.incoming(wire::parse(&message.to_string()).unwrap());
        let asked = hooked(&translator, &child);
        assert!(!asked.extra.contains_key(TURN), "{asked:?}");
        named.push(asked.subagent_call().map(str::to_owned));
        assert_eq!(hooked(&translator, &own).subagent_call(), None);
    }

    let call = "call_35a65467c52a497cbc25eb8b326c586d";
    named.dedup();
    assert_eq!(named, [None, Some(call.to_owned()), None]);
}

#[test]
fn an_mcp_tool_is_asked_about_under_its_claude_code_name() {
    let run = run(
        include_str!("../../tests/fixtures/mcp.jsonl"),
        "Call the echo tool.",
        |_| Some(PermissionDecision::allow()),
    );

    let call = "exec-19151c29-3860-4731-9c37-7d5b89d5208d";
    let shape = run.shape();
    let expected = [
        format!("call mcp__echo__echo {call}"),
        format!("ask mcp__echo__echo {call}"),
        format!("result {call} failed=false"),
    ];
    assert_in_order(&shape, &expected);
    assert_eq!(
        run.replies(),
        [&json!({"id": 0, "result": {"action": "accept", "content": {}}})]
    );
    let Some(Event::Init(init)) = run.events.first() else {
        panic!("no init first")
    };
    let servers: Vec<(&str, &str)> = init
        .mcp_servers
        .iter()
        .map(|server| (server.name.as_str(), server.status.as_str()))
        .collect();
    assert_eq!(
        servers,
        [("codex_apps", "connected"), ("echo", "connected")]
    );
}

#[test]
fn messages_sent_during_a_turn_start_the_next_one_together() {
    let mut translator = translator();

    assert_eq!(translator.user_message("first").len(), 1);
    assert_eq!(translator.user_message("second"), []);
    assert_eq!(translator.user_message("third"), []);
    notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t1"}}),
    );
    let ended = notify(
        &mut translator,
        "turn/completed",
        json!({"turn": {"id": "t1", "status": "completed"}}),
    );

    let [Output::Event(Event::Result(_)), Output::Send(next)] = &ended[..] else {
        panic!("{ended:?}")
    };
    assert_eq!(next["params"]["input"][0]["text"], "second\nthird");
    let started = notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t2"}}),
    );
    assert_eq!(described(&started), ["init", "replay second\nthird"]);
}

/// The daemon's queue sends its next message once the turn's result
/// arrives, at `turn/completed`: it starts a turn of its own, which Codex
/// takes.
#[test]
fn a_message_queued_in_the_daemon_starts_a_turn_codex_takes_once_the_last_ends() {
    let mut translator = translator();
    translator.user_message("first");
    notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t1"}}),
    );

    let ended = notify(
        &mut translator,
        "turn/completed",
        json!({"turn": {"id": "t1", "status": "completed"}}),
    );
    let queued = translator.user_message("queued");
    let [Output::Send(start)] = &queued[..] else {
        panic!("{queued:?}")
    };
    let answered = json!({"id": start["id"], "result": {"turn": {"id": "t2"}}});
    let taken = translator.incoming(wire::parse(&answered.to_string()).unwrap());
    let started = notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t2"}}),
    );

    assert_eq!(described(&ended), ["end failed=false"]);
    assert_eq!(start["method"], "turn/start");
    assert_eq!(start["params"]["input"][0]["text"], "queued");
    assert!(described(&taken).is_empty(), "{taken:?}");
    assert_eq!(described(&started), ["init", "replay queued"]);
}

#[test]
fn a_turn_codex_refuses_to_start_still_replays_and_ends() {
    let mut translator = translator();
    let [Output::Send(start)] = &translator.user_message("hello")[..] else {
        panic!()
    };
    let refused = json!({"id": start["id"], "error": {"code": -32600, "message": "bad model"}});

    let ended = translator.incoming(wire::parse(&refused.to_string()).unwrap());

    let shape = described(&ended);
    assert_eq!(
        shape,
        ["untaken replay hello", "failure Other", "end failed=true"]
    );
    assert_eq!(translator.user_message("again").len(), 1);
}

#[test]
fn an_interrupt_waits_for_codex_to_name_the_turn() {
    let mut translator = translator();
    assert!(translator.interrupt().is_none());
    translator.user_message("hello");

    assert!(translator.interrupt().is_none());
    let started = translator.incoming(
        wire::parse(
            &json!({"method": "turn/started", "params": {"threadId": THREAD, "turn": {"id": "t1"}}})
                .to_string(),
        )
        .unwrap(),
    );

    let interrupt = started.iter().find_map(|output| match output {
        Output::Send(message) if message["method"] == "turn/interrupt" => Some(message.clone()),
        _ => None,
    });
    assert_eq!(
        interrupt.unwrap()["params"],
        json!({"threadId": THREAD, "turnId": "t1"})
    );
}

#[test]
fn requests_concierge_has_no_answer_for_are_turned_down() {
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach("t".to_owned(), MODEL.to_owned());
    let asked = |method: &str| {
        json!({"id": "r1", "method": method, "params": {"threadId": "t"}}).to_string()
    };

    let call = translator.incoming(wire::parse(&asked("item/tool/call")).unwrap());
    let form = translator.incoming(wire::parse(&asked("mcpServer/elicitation/request")).unwrap());

    let [Output::Send(call)] = &call[..] else {
        panic!("{call:?}")
    };
    assert_eq!(call["id"], "r1");
    assert_eq!(call["error"]["code"], wire::METHOD_NOT_FOUND);
    assert_eq!(
        form,
        [Output::Send(
            json!({"id": "r1", "result": {"action": "decline"}})
        )]
    );
}

#[test]
fn a_refused_command_is_declined_and_only_an_interrupting_no_cancels() {
    let thread = "t";
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach(thread.to_owned(), MODEL.to_owned());
    let mut ask = |id: u64| {
        let request = json!({"id": id, "method": "item/commandExecution/requestApproval",
            "params": {"threadId": thread, "itemId": format!("exec-{id}"),
                       "command": "/bin/zsh -lc 'ls -la'",
                       "availableDecisions": ["accept", "cancel"]}});
        let asked = translator.incoming(wire::parse(&request.to_string()).unwrap());
        asked
            .into_iter()
            .find_map(|output| match output {
                Output::Event(Event::PermissionRequest(request)) => Some(request.id),
                _ => None,
            })
            .unwrap()
    };
    let first = ask(1);
    let second = ask(2);

    // Codex takes `decline` though it didn't offer it, and goes on.
    let declined = translator
        .answer(&first, &PermissionDecision::deny("no"))
        .unwrap();
    let interrupting = PermissionDecision::Deny {
        message: "stop".to_owned(),
        interrupt: true,
    };
    let cancelled = translator.answer(&second, &interrupting).unwrap();

    assert_eq!(
        declined,
        [Output::Send(
            json!({"id": 1, "result": {"decision": "decline"}})
        )]
    );
    assert_eq!(
        cancelled,
        [Output::Send(
            json!({"id": 2, "result": {"decision": "cancel"}})
        )]
    );
}

const THREAD: &str = "01a15d9d-9385-7c73-9d4b-e17628db38e0";

/// A translator on `THREAD` with nothing sent yet.
fn translator() -> Translator {
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach(THREAD.to_owned(), MODEL.to_owned());
    translator
}

/// Codex's notification `method` about `THREAD`, with `params` added.
fn notify(translator: &mut Translator, method: &str, params: Value) -> Vec<Output> {
    let mut params = params;
    params["threadId"] = THREAD.into();
    let line = json!({"method": method, "params": params}).to_string();
    translator.incoming(wire::parse(&line).unwrap())
}

/// Codex's request `method` under `id`, about `THREAD`.
fn ask(translator: &mut Translator, id: u64, method: &str, params: Value) -> Vec<Output> {
    let mut params = params;
    params["threadId"] = THREAD.into();
    let line = json!({"id": id, "method": method, "params": params}).to_string();
    translator.incoming(wire::parse(&line).unwrap())
}

/// The permission requests among `outputs`, as tool, call and input.
pub(super) fn asked(outputs: &[Output]) -> Vec<(String, Option<String>, Value)> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Event(Event::PermissionRequest(request)) => Some((
                request.tool_name.clone(),
                request.tool_use_id.clone(),
                request.input.clone(),
            )),
            _ => None,
        })
        .collect()
}

/// Starts the MCP call `id` of `server`'s `tool` with `arguments`.
fn mcp_call(translator: &mut Translator, id: &str, server: &str, tool: &str, arguments: &Value) {
    let item = json!({"type": "mcpToolCall", "id": id, "server": server, "tool": tool,
        "status": "inProgress", "arguments": arguments});
    notify(
        translator,
        "item/started",
        json!({"turnId": "t", "item": item}),
    );
}

/// Codex's approval of an MCP call of `server`, as Codex 0.163 words it.
fn mcp_approval(server: &str, tool: Option<&str>, arguments: Option<Value>) -> Value {
    let mut meta = json!({"codex_approval_kind": "mcp_tool_call"});
    if let Some(arguments) = arguments {
        meta["tool_params"] = arguments;
    }
    let message = tool.map_or_else(
        || format!("Allow the {server} MCP server to run a tool?"),
        |tool| format!("Allow the {server} MCP server to run tool \"{tool}\"?"),
    );
    json!({"turnId": "t", "serverName": server, "mode": "form", "_meta": meta,
        "message": message, "requestedSchema": {"type": "object", "properties": {}}})
}

#[test]
fn an_mcp_approval_names_the_call_it_is_about_not_the_newest_of_its_server() {
    let mut translator = translator();
    translator.user_message("tidy up");
    mcp_call(
        &mut translator,
        "c1",
        "files",
        "delete_file",
        &json!({"path": "a"}),
    );
    mcp_call(
        &mut translator,
        "c2",
        "files",
        "read_file",
        &json!({"path": "b"}),
    );

    let approval = mcp_approval("files", Some("delete_file"), Some(json!({"path": "a"})));
    let outputs = ask(
        &mut translator,
        0,
        "mcpServer/elicitation/request",
        approval,
    );

    assert_eq!(
        asked(&outputs),
        [(
            "mcp__files__delete_file".to_owned(),
            Some("c1".to_owned()),
            json!({"path": "a"})
        )]
    );
}

#[test]
fn an_mcp_approval_it_cant_match_to_one_tool_is_named_after_the_tool_it_names() {
    let mut translator = translator();
    translator.user_message("tidy up");
    // Calls of two tools with the same arguments, and a message naming
    // neither: no telling which it is.
    mcp_call(
        &mut translator,
        "c1",
        "files",
        "delete_file",
        &json!({"path": "a"}),
    );
    mcp_call(
        &mut translator,
        "c2",
        "files",
        "read_file",
        &json!({"path": "a"}),
    );

    let unnamed = ask(
        &mut translator,
        0,
        "mcpServer/elicitation/request",
        mcp_approval("files", None, Some(json!({"path": "a"}))),
    );
    // No call at all: the tool the message names.
    let uncalled = ask(
        &mut translator,
        1,
        "mcpServer/elicitation/request",
        mcp_approval("echo", Some("echo"), Some(json!({"text": "hi"}))),
    );

    assert_eq!(
        asked(&unnamed),
        [(
            "mcp__files__unknown_tool".to_owned(),
            None,
            json!({"path": "a"})
        )]
    );
    assert_eq!(
        asked(&uncalled),
        [("mcp__echo__echo".to_owned(), None, json!({"text": "hi"}))]
    );
}

#[test]
fn a_file_change_asked_about_before_its_item_is_asked_as_a_delete() {
    let mut translator = translator();
    translator.user_message("tidy up");

    let rooted = ask(
        &mut translator,
        0,
        "item/fileChange/requestApproval",
        json!({"turnId": "t", "itemId": "patch", "grantRoot": "/w/it's"}),
    );
    let unrooted = ask(
        &mut translator,
        1,
        "item/fileChange/requestApproval",
        json!({"turnId": "t", "itemId": "other"}),
    );

    let [(tool, None, input)] = &asked(&rooted)[..] else {
        panic!("{rooted:?}")
    };
    assert_eq!(tool, "Bash");
    assert_eq!(input["command"], r#"rm -- '/w/it'"'"'s'"#);
    assert_eq!(asked(&unrooted)[0].2["command"], "rm -- '.'");
}

#[test]
fn every_request_of_a_subagents_thread_names_the_call_that_started_it() {
    let mut translator = Translator::new(None, json!({}));
    translator.attach(THREAD.to_owned(), MODEL.to_owned());
    translator.user_message("tidy up");
    let mut heard = |line: Value| translator.incoming(wire::parse(&line.to_string()).unwrap());
    let started = |thread: &str, item: Value| {
        json!({"method": "item/started",
            "params": {"threadId": thread, "turnId": "t", "item": item}})
    };
    let echo = |id: &str| {
        json!({"type": "mcpToolCall", "id": id, "server": "echo", "tool": "echo",
            "arguments": {"say": "hi"}, "status": "inProgress"})
    };
    heard(started(
        THREAD,
        json!({"type": "subAgentActivity", "id": "call-agent", "agentThreadId": "child",
            "agentPath": "/root/tidy", "kind": "started"}),
    ));
    heard(started("child", echo("child-echo")));
    heard(started(THREAD, echo("own-echo")));
    let mut asks = |id: u64, method: &str, params: Value| {
        let outputs = heard(json!({"id": id, "method": method, "params": params}));
        outputs.into_iter().find_map(|output| match output {
            Output::Event(Event::PermissionRequest(request)) => Some((
                request.tool_use_id.clone(),
                request.subagent_call().map(str::to_owned),
            )),
            _ => None,
        })
    };
    let approval = |thread: &str| {
        json!({"threadId": thread, "serverName": "echo",
            "_meta": {"codex_approval_kind": "mcp_tool_call", "tool_name": "echo",
                "tool_params": {"say": "hi"}}})
    };
    let by_subagent = Some("call-agent".to_owned());

    let change = json!({"threadId": "child", "turnId": "t", "itemId": "patch"});
    assert_eq!(
        asks(1, "item/fileChange/requestApproval", change),
        Some((None, by_subagent.clone())),
        "a file change asked about before its item"
    );
    assert_eq!(
        asks(2, "mcpServer/elicitation/request", approval("child")),
        Some((Some("child-echo".to_owned()), by_subagent))
    );
    assert_eq!(
        asks(3, "mcpServer/elicitation/request", approval(THREAD)),
        Some((Some("own-echo".to_owned()), None))
    );
}

/// Returns the line [`describe`] makes of each event among `outputs`, in
/// order.
fn described(outputs: &[Output]) -> Vec<String> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Event(event) => Some(describe(event)),
            Output::Send(_) => None,
        })
        .collect()
}

/// Fails unless every line of `expected` is in `shape`, first occurrences in
/// the order given.
fn assert_in_order(shape: &[String], expected: &[String]) {
    let positions: Vec<Option<usize>> = expected
        .iter()
        .map(|line| shape.iter().position(|seen| seen == line))
        .collect();
    assert!(
        positions.iter().all(Option::is_some) && positions.is_sorted(),
        "{shape:#?}"
    );
}

/// The methods of what `outputs` sends Codex.
fn sent_methods(outputs: &[Output]) -> Vec<String> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Send(message) => message["method"].as_str().map(str::to_owned),
            Output::Event(_) => None,
        })
        .collect()
}

#[test]
fn an_interrupt_of_a_turn_codex_then_refuses_ends_with_it() {
    let mut translator = translator();
    let [Output::Send(start)] = &translator.user_message("hello")[..] else {
        panic!()
    };
    let start = start["id"].clone();
    assert_eq!(translator.user_message("never mind"), []);
    assert!(translator.interrupt().is_none());
    let refused = json!({"id": start, "error": {"code": -32600, "message": "bad model"}});

    let ended = translator.incoming(wire::parse(&refused.to_string()).unwrap());

    assert_eq!(sent_methods(&ended), Vec::<String>::new());
    assert_eq!(
        sent_methods(&translator.user_message("again")),
        ["turn/start"]
    );
    let started = notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t2"}}),
    );
    assert_eq!(sent_methods(&started), Vec::<String>::new());
}

#[test]
fn a_turn_interrupted_elsewhere_starts_what_waited_and_one_interrupted_here_drops_it() {
    let mut translator = translator();
    translator.user_message("first");
    translator.user_message("second");
    notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t1"}}),
    );

    // Codex, or another client, interrupted it.
    let ended = notify(
        &mut translator,
        "turn/completed",
        json!({"turn": {"id": "t1", "status": "interrupted"}}),
    );
    let [.., Output::Event(Event::Result(_)), Output::Send(next)] = &ended[..] else {
        panic!("{ended:?}")
    };
    assert_eq!(next["params"]["input"][0]["text"], "second");

    notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t2"}}),
    );
    translator.user_message("third");
    assert!(translator.interrupt().is_some());
    let ended = notify(
        &mut translator,
        "turn/completed",
        json!({"turn": {"id": "t2", "status": "interrupted"}}),
    );
    assert_eq!(sent_methods(&ended), Vec::<String>::new());
}

#[test]
fn a_local_interrupt_drops_what_waited_whatever_the_turn_ends_as_and_keeps_what_follows() {
    let mut translator = translator();
    translator.user_message("first");
    notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t1"}}),
    );
    translator.user_message("second");
    assert!(translator.interrupt().is_some());
    translator.user_message("third");

    let ended = notify(
        &mut translator,
        "turn/completed",
        json!({"turn": {"id": "t1", "status": "completed"}}),
    );

    let [.., Output::Event(Event::Result(_)), Output::Send(next)] = &ended[..] else {
        panic!("{ended:?}")
    };
    assert_eq!(next["params"]["input"][0]["text"], "third");
}

#[test]
fn an_interrupt_before_the_turn_has_an_id_is_sent_once_on_the_first_id() {
    let mut translator = translator();
    let sent = translator.user_message("hello");
    let [Output::Send(start)] = &sent[..] else {
        panic!("{sent:?}")
    };
    assert!(translator.interrupt().is_none());

    let line = json!({"id": start["id"], "result": {"turn": {"id": "t1"}}}).to_string();
    let replied = translator.incoming(wire::parse(&line).unwrap());
    assert_eq!(sent_methods(&replied), ["turn/interrupt"]);

    let started = notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t1"}}),
    );
    assert_eq!(sent_methods(&started), Vec::<String>::new());
}

#[test]
fn when_codex_stops_its_last_answer_goes_on_and_its_open_calls_fail() {
    let mut translator = translator();
    translator.user_message("look around");
    notify(
        &mut translator,
        "turn/started",
        json!({"turn": {"id": "t1"}}),
    );
    mcp_call(
        &mut translator,
        "c1",
        "files",
        "read_file",
        &json!({"path": "a"}),
    );
    let answer = json!({"type": "agentMessage", "id": "m1", "text": "Nearly done",
        "phase": "final_answer"});
    let held = notify(
        &mut translator,
        "item/completed",
        json!({"turnId": "t1", "item": answer}),
    );
    assert_eq!(held, []);

    let ended = described(&translator.ended());

    assert_eq!(ended, ["text Nearly done", "result c1 failed=true"]);
    assert_eq!(translator.ended(), []);
}

/// Checks that only the attached thread's goal reaches the Session.
#[test]
fn goal_notifications_report_updates_and_clear() {
    use ensemblr_harness::GoalStatus;

    let mut translator = Translator::new(None, json!({}));
    translator.attach("main".to_owned(), MODEL.to_owned());
    let update = |thread: &str| wire::Incoming::Notification {
        method: "thread/goal/updated".to_owned(),
        params: json!({"threadId": thread, "goal": {
            "objective": "ship", "status": "usageLimited", "tokensUsed": 13,
            "tokenBudget": 42, "timeUsedSeconds": 5
        }}),
    };
    let child = translator.incoming(update("child"));
    assert_eq!(child.len(), 0, "{child:?}");
    assert!(matches!(
        &translator.incoming(update("main"))[..],
        [Output::Event(Event::Goal(Some(goal)))]
            if goal.objective == "ship" && goal.status == GoalStatus::UsageLimited
                && goal.tokens_used == Some(13) && goal.token_budget == Some(42)
                && goal.elapsed_secs == Some(5)
    ));
    assert!(matches!(
        &translator.incoming(wire::Incoming::Notification {
            method: "thread/goal/cleared".to_owned(),
            params: json!({"threadId": "main"}),
        })[..],
        [Output::Event(Event::Goal(None))]
    ));
}
