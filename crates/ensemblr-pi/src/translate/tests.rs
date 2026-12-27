//! The recorded runs in `tests/fixtures/` through the translator, checked
//! against the event order the daemon's Task actor relies on, and the
//! cases no recording reached, from records written by hand.

use std::collections::HashMap;

use ensemblr_harness::Turns;
use ensemblr_harness::{
    ContentBlock, Delta, Event, PermissionDecision, PermissionRequestId, QuestionRequest, Reply,
    StreamEvent, UserMessage,
};
use serde_json::{Value, json};

use super::{Output, Paths, Translator};
use crate::wire;

mod failures;

const MODEL: &str = "openai-codex/gpt-6-luna";

fn translator() -> Translator {
    let mut translator = Translator::new(
        "28a5b85d-1e6e-45f4-a642-61ac2d4563c8".to_owned(),
        Paths {
            working_directory: "/home/user/work".into(),
            home: Some("/home/user".into()),
        },
    );
    translator.attach(
        MODEL.to_owned(),
        HashMap::from([(MODEL.to_owned(), 272_000)]),
        vec!["skill:code-review".to_owned()],
    );
    translator
}

/// What one recorded run came to.
#[derive(Default)]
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

    /// The answers written to the extension's dialogs.
    fn answers(&self) -> Vec<&Value> {
        self.sent
            .iter()
            .filter(|message| message["type"] == "extension_ui_response")
            .collect()
    }

    fn take(&mut self, outputs: Vec<Output>) -> Vec<Event> {
        let mut events = Vec::new();
        for output in outputs {
            match output {
                Output::Event(event) => events.push(event),
                Output::Send(message) => self.sent.push(message),
            }
        }
        events
    }
}

/// Names the event and the fields needed to compare recorded event order.
fn describe(event: &Event) -> String {
    match event {
        Event::Init(init) => format!("init {}", init.model),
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
            let error = message.error.as_ref().map_or("", |_| "error ");
            let blocks: Vec<String> = message
                .message
                .content
                .iter()
                .map(|block| format!("{error}{}", describe_block(block)))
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
        Event::Compaction(phase) => format!("compaction {phase:?}"),
        Event::Result(result) => format!("end failed={}", result.is_error),
        Event::System(system) => format!("system {}", system.subtype),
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
    let results: Vec<String> = message.message.content.iter().map(describe_block).collect();
    results.join(" | ")
}

fn describe_block(block: &ContentBlock) -> String {
    match block {
        ContentBlock::Text { text, .. } => format!("text {text}"),
        ContentBlock::Thinking { .. } => "thinking".to_owned(),
        ContentBlock::ToolUse { name, .. } => format!("call {name}"),
        ContentBlock::ToolResult { is_error, .. } => format!("result failed={is_error}"),
        ContentBlock::Other(other) => format!("{other:?}"),
    }
}

/// Feeds `lines` to `translator`, answering each permission request and
/// Question with what `decide` says, or leaving it waiting when it says
/// nothing, and calling `after` with each event handed on.
fn feed(
    translator: &mut Translator,
    run: &mut Run,
    lines: &str,
    mut decide: impl FnMut(&Event) -> Option<PermissionDecision>,
    mut after: impl FnMut(&mut Translator, &Event, &mut Run),
) {
    for line in lines.lines().filter(|line| !line.is_empty()) {
        let incoming = wire::parse(line).unwrap();
        let mut pending = translator.incoming(incoming);
        while !pending.is_empty() {
            let events = run.take(std::mem::take(&mut pending));
            for event in events {
                let asked = match &event {
                    Event::PermissionRequest(request) => Some(request.id.clone()),
                    Event::Question(request) => Some(request.id.clone()),
                    _ => None,
                };
                if let (Some(id), Some(decision)) = (asked, decide(&event)) {
                    pending.extend(translator.answer(&id, &decision).unwrap());
                }
                after(translator, &event, run);
                run.events.push(event);
            }
        }
    }
}

/// Sends `text`, then feeds the recorded run `fixture`.
fn run(fixture: &str, text: &str, decide: impl FnMut(&Event) -> Option<PermissionDecision>) -> Run {
    let mut translator = translator();
    let mut run = Run::default();
    let sent = translator.user_message(text);
    run.take(sent);
    feed(&mut translator, &mut run, fixture, decide, |_, _, _| {});
    run
}

/// Picks every Question's first option.
fn first_options(event: &Event) -> PermissionDecision {
    match event {
        Event::Question(request) => {
            let replies: Vec<Reply> = request
                .questions
                .iter()
                .map(|question| Reply {
                    picked: vec![question.options[0].label.clone()],
                    ..Reply::default()
                })
                .collect();
            request.answer(&replies).unwrap().decision
        }
        _ => PermissionDecision::allow(),
    }
}

const QUESTION_PROMPT: &str = "Use the write tool to create hello.txt containing the word hi. \
    Then run cat hello.txt with the bash tool. Then use the AskUserQuestion tool to ask me \
    whether I prefer red or blue. Finally reply with one short sentence.";

#[test]
fn tool_calls_and_a_question_ask_first_and_end_with_the_context_window() {
    let run = run(
        include_str!("../../tests/fixtures/question.jsonl"),
        QUESTION_PROMPT,
        |event| Some(first_options(event)),
    );

    assert_eq!(
        run.shape(),
        [
            format!("init {MODEL}"),
            format!("replay {QUESTION_PROMPT}"),
            "message start".to_owned(),
            "call Write".to_owned(),
            "ask Write call_23436d525ad94fbe85e5070fc4c2d3e4|fc_087c3243cfd86759016ad8b4d1042081918930f2abbba1b6df".to_owned(),
            "result failed=false".to_owned(),
            "message start".to_owned(),
            "call Bash".to_owned(),
            "ask Bash call_44351743925e4a52a948c33aec622dcd|fc_087c3243cfd86759016ad8b4d245208191b7a3ff05e30568a5".to_owned(),
            "result failed=false".to_owned(),
            "message start".to_owned(),
            "call AskUserQuestion".to_owned(),
            "question Do you prefer red or blue?".to_owned(),
            "result failed=false".to_owned(),
            "message start".to_owned(),
            "block start".to_owned(),
            "delta".to_owned(),
            "text You prefer red. I created `hello.txt` with “hi” and verified it with `cat`. Skipped additional checks.".to_owned(),
            "end failed=false".to_owned(),
        ]
    );
    assert_eq!(
        run.sent[0],
        json!({"id": "1", "type": "prompt", "message": QUESTION_PROMPT,
               "streamingBehavior": "followUp"})
    );
    let answers: Vec<&str> = run
        .answers()
        .iter()
        .map(|answer| answer["value"].as_str().unwrap())
        .collect();
    assert_eq!(
        answers,
        [
            r#"{"behavior":"allow"}"#,
            r#"{"behavior":"allow"}"#,
            r#"{"answers":{"Do you prefer red or blue?":"Red"}}"#,
        ]
    );
    assert_eq!(
        run.answers()[0]["id"],
        "b02062fc-2c17-4d4e-8d7d-8d0c99b402b6"
    );

    let Some(Event::Assistant(write)) = run.events.get(3) else {
        panic!("{:?}", run.events.get(3))
    };
    let ContentBlock::ToolUse { input, .. } = &write.message.content[0] else {
        panic!("{write:?}")
    };
    assert_eq!(
        input,
        &json!({"file_path": "/home/user/work/hello.txt", "content": "hi\n"})
    );
    assert_eq!(write.message.model, MODEL);
    assert_eq!(write.context_window_used(), Some(15_469));
    // The answer states the model's window, so the meter reads it mid-turn.
    assert_eq!(write.context_window(), Some(272_000));
    let Some(Event::PermissionRequest(asked)) = run.events.get(4) else {
        panic!("{:?}", run.events.get(4))
    };
    assert_eq!(asked.input, *input);
    assert_eq!(
        asked.id,
        PermissionRequestId::new("pi-b02062fc-2c17-4d4e-8d7d-8d0c99b402b6".to_owned())
    );

    let Some(Event::User(output)) = run.events.get(9) else {
        panic!("{:?}", run.events.get(9))
    };
    let ContentBlock::ToolResult { content, .. } = &output.message.content[0] else {
        panic!("{output:?}")
    };
    assert_eq!(content, &json!("hi\n"));

    let Some(Event::Result(result)) = run.events.last() else {
        panic!("{:?}", run.events.last())
    };
    assert_eq!(result.context_window(MODEL), Some(272_000));
    assert!(
        result
            .result
            .as_deref()
            .is_some_and(|text| text.starts_with("You prefer red."))
    );
    assert!(result.duration_ms > 0);
}

#[test]
fn a_denied_call_fails_and_the_turn_goes_on() {
    let run = run(
        include_str!("../../tests/fixtures/denied.jsonl"),
        "Run the shell command ls with the bash tool. If it is refused, don't retry; reply with exactly: refused",
        |_| Some(PermissionDecision::deny("The user doesn't want this run.")),
    );

    let shape = run.shape();
    assert_eq!(
        shape[3..],
        [
            "call Bash",
            "ask Bash call_5a3fce22b5fb44dba0003016de8c2466|fc_0681e18ea43e96b0016ad8badf04d8819199c652f311062aba",
            "result failed=true",
            "message start",
            "block start",
            "delta",
            "text refused",
            "end failed=false",
        ]
    );
    let value: Value = serde_json::from_str(run.answers()[0]["value"].as_str().unwrap()).unwrap();
    assert_eq!(
        value,
        json!({"behavior": "deny", "interrupt": false, "message": "The user doesn't want this run."})
    );
}

#[test]
fn an_aborted_turn_fails_its_call_drops_what_waited_and_ends_failed() {
    let mut translator = translator();
    let mut run = Run::default();
    let sent = translator
        .user_message("Run the shell command 'sleep 30' with the bash tool, then reply: slept");
    run.take(sent);
    feed(
        &mut translator,
        &mut run,
        include_str!("../../tests/fixtures/aborted.jsonl"),
        |_| Some(PermissionDecision::allow()),
        |translator, event, run| {
            if matches!(event, Event::PermissionRequest(_)) {
                let ignored = translator.user_message("and then this");
                assert_eq!(ignored, []);
                let (_, abort) = translator.interrupt().unwrap();
                run.sent.push(abort);
            }
        },
    );

    let shape = run.shape();
    assert_eq!(
        shape[3..],
        [
            "call Bash",
            "ask Bash call_5c1cc21d5dc84931adf90f853e6a964c|fc_00c4f5c772e7050b016ad8bae80d208191aaf6091d5234ce73",
            "result failed=true",
            "message start",
            "end failed=true",
        ]
    );
    assert!(run.sent.contains(&json!({"id": "2", "type": "abort"})));
    // The message that waited was dropped: the prompt, the allow and the
    // abort went out, and no prompt after them.
    assert_eq!(run.sent.len(), 3, "{:?}", run.sent);
    let Some(Event::Result(result)) = run.events.last() else {
        panic!()
    };
    assert_eq!(result.errors, Vec::<String>::new());
}

/// A refused prompt publishes Pi’s original error before the failed result.
#[test]
fn a_refused_prompt_replays_untaken_says_why_and_ends_failed() {
    let run = run(
        include_str!("../../tests/fixtures/refused.jsonl"),
        "Reply with the single word: hi",
        |_| None,
    );

    // Pi kept nothing, so nothing says the session exists: no replay of a
    // kept message, and no message of the model's own.
    assert_eq!(
        run.shape(),
        [
            "untaken replay Reply with the single word: hi",
            "failure Other",
            "end failed=true"
        ]
    );
    let Some(Event::Result(result)) = run.events.last() else {
        panic!()
    };
    assert!(result.errors[0].starts_with("Pi couldn't start the turn: No API key found"));
    assert!(matches!(&run.events[1], Event::Failure(failure)
        if failure.text.as_deref().is_some_and(|text| text.starts_with("No API key found"))));
}

#[test]
fn the_message_after_a_refused_prompt_starts_a_turn_of_its_own() {
    let mut translator = translator();
    translator.user_message("hi");
    events(
        &mut translator,
        &[
            json!({"id": "1", "type": "response", "command": "prompt", "success": false,
                 "error": "No API key found for mistral."}),
        ],
    );

    let again = translator.user_message("again");

    assert!(
        matches!(&again[..], [Output::Send(prompt)] if prompt["message"] == "again"),
        "{again:?}"
    );
}

/// Hand-written records for what no recording reached.
fn events(translator: &mut Translator, records: &[Value]) -> Run {
    let mut run = Run::default();
    let lines: Vec<String> = records.iter().map(Value::to_string).collect();
    feed(
        translator,
        &mut run,
        &lines.join("\n"),
        |_| None,
        |_, _, _| {},
    );
    run
}

fn started() -> Value {
    json!({"id": "1", "type": "response", "command": "prompt", "success": true,
           "data": {"disposition": "started"}})
}

#[test]
fn a_steer_is_replayed_when_pi_adds_it_and_one_pi_never_added_is_untaken() {
    let mut translator = translator();
    assert_eq!(translator.steer("idle"), None);
    translator.user_message("one");
    let (_, steer) = translator.steer("two").unwrap();
    translator.steered("two");
    translator.steered("three");
    let user = |text: &str| json!({"type": "message_end", "message": {"role": "user", "content": text, "timestamp": 1}});

    let run = events(
        &mut translator,
        &[
            started(),
            json!({"type": "agent_start"}),
            user("one"),
            user("two"),
            json!({"type": "agent_end", "messages": []}),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );

    assert_eq!(steer, json!({"id": "2", "type": "steer", "message": "two"}));
    assert_eq!(
        run.shape(),
        [
            format!("init {MODEL}"),
            "replay one".to_owned(),
            "replay two".to_owned(),
            "untaken replay three".to_owned(),
            "end failed=false".to_owned()
        ]
    );
    assert!(translator.steer("after").is_none());
}

#[test]
fn messages_sent_during_a_turn_start_the_next_one_together() {
    let mut translator = translator();
    let first = translator.user_message("one");
    assert_eq!(first.len(), 1);
    assert_eq!(translator.user_message("two"), []);
    assert_eq!(translator.user_message("three"), []);

    let run = events(
        &mut translator,
        &[
            started(),
            json!({"type": "agent_start"}),
            json!({"type": "message_end", "message": {"role": "user", "content": "one", "timestamp": 1}}),
            json!({"type": "agent_end", "messages": []}),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );

    assert_eq!(
        run.shape(),
        [
            format!("init {MODEL}"),
            "replay one".to_owned(),
            "end failed=false".to_owned()
        ]
    );
    assert_eq!(
        run.sent,
        [json!({"id": "2", "type": "prompt", "message": "two\nthree",
                "streamingBehavior": "followUp"})]
    );
}

/// The daemon's queue sends its next message once the turn's result
/// arrives: that is at `agent_settled`, never at `agent_end`, while Pi may
/// still stream, and Pi takes the message as a turn of its own.
#[test]
fn a_message_queued_in_the_daemon_starts_a_turn_pi_takes_once_the_last_ends() {
    let mut translator = translator();
    translator.user_message("one");
    let user = |text: &str| json!({"type": "message_end", "message": {"role": "user", "content": text, "timestamp": 1}});

    let streaming = events(
        &mut translator,
        &[
            started(),
            json!({"type": "agent_start"}),
            user("one"),
            json!({"type": "agent_end", "messages": []}),
        ],
    );
    let settled = events(
        &mut translator,
        &[json!({"type": "agent_settled", "aborted": false})],
    );
    let queued = translator.user_message("queued");
    let next = events(
        &mut translator,
        &[
            json!({"id": "2", "type": "response", "command": "prompt", "success": true,
                   "data": {"disposition": "started"}}),
            json!({"type": "agent_start"}),
            user("queued"),
        ],
    );

    assert_eq!(
        streaming.shape(),
        [format!("init {MODEL}"), "replay one".to_owned()]
    );
    assert_eq!(settled.shape(), ["end failed=false"]);
    assert!(
        matches!(&queued[..], [Output::Send(prompt)]
            if *prompt == json!({"id": "2", "type": "prompt", "message": "queued",
                                 "streamingBehavior": "followUp"})),
        "{queued:?}"
    );
    assert_eq!(
        next.shape(),
        [format!("init {MODEL}"), "replay queued".to_owned()]
    );
}

#[test]
fn a_command_an_extension_handled_is_a_whole_turn_and_a_run_it_asks_for_another() {
    let mut translator = translator();
    translator.user_message("/review");

    let run = events(
        &mut translator,
        &[
            json!({"id": "1", "type": "response", "command": "prompt", "success": true,
                 "data": {"disposition": "handled"}}),
            // The command's `pi.sendMessage(..., {triggerTurn: true})`.
            json!({"type": "agent_start"}),
            json!({"type": "message_end", "message": {"role": "custom", "customType": "review",
                   "content": "Review the diff."}}),
            json!({"type": "message_start", "message": {"role": "assistant", "content": []}}),
            json!({"type": "message_end", "message": {"role": "assistant",
                   "content": [{"type": "text", "text": "Looks fine."}],
                   "provider": "mistral", "model": "devstral-medium-latest",
                   "stopReason": "stop"}}),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );

    assert_eq!(
        run.shape(),
        [
            // Pi keeps no message for the command it ran itself.
            format!("init {MODEL}"),
            "untaken replay /review".to_owned(),
            "end failed=false".to_owned(),
            // The run it asked for: a turn nobody here sent a message for.
            format!("init {MODEL}"),
            "message start".to_owned(),
            "text Looks fine.".to_owned(),
            "end failed=false".to_owned(),
        ]
    );
}

#[test]
fn a_message_sent_as_pi_starts_a_run_by_itself_joins_that_run() {
    let mut translator = translator();
    translator.user_message("/review");
    events(
        &mut translator,
        &[
            json!({"id": "1", "type": "response", "command": "prompt", "success": true,
                 "data": {"disposition": "handled"}}),
        ],
    );
    // Sent before Pi says it started the command's run, so Pi queues it.
    translator.user_message("and the tests");

    let run = events(
        &mut translator,
        &[
            json!({"type": "agent_start"}),
            json!({"id": "2", "type": "response", "command": "prompt", "success": true,
                   "data": {"disposition": "queued"}}),
            json!({"type": "message_end", "message": {"role": "user",
                   "content": "and the tests"}}),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );

    assert_eq!(
        run.shape(),
        [
            format!("init {MODEL}"),
            "replay and the tests".to_owned(),
            "end failed=false".to_owned(),
        ]
    );
}

/// A permission dialog's placeholder, as the extension writes it.
fn asked(call: &str, parent: Option<&str>, tool: &str, input: &Value) -> String {
    json!({"toolCallId": call, "parentToolCallId": parent, "toolName": tool, "input": input})
        .to_string()
}

#[test]
fn a_call_another_tool_made_asks_without_a_call_of_its_own() {
    let mut translator = translator();
    translator.user_message("run the script");
    let script = json!({"code": "await bash({command: 'touch /tmp/x'})"});
    let nested = json!({"command": "touch /tmp/x"});
    let records = [
        started(),
        json!({"type": "agent_start"}),
        json!({"type": "message_end", "message": {"role": "user", "content": "run the script"}}),
        json!({"type": "message_end", "message": {"role": "assistant",
               "content": [{"type": "toolCall", "id": "c1", "name": "codemode",
                            "arguments": script}],
               "provider": "mistral", "model": "devstral-medium-latest", "stopReason": "toolUse"}}),
        json!({"type": "tool_execution_start", "toolCallId": "c1", "toolName": "codemode",
               "args": script}),
        json!({"type": "extension_ui_request", "id": "d1", "method": "input",
               "title": "concierge:permission",
               "placeholder": asked("c1", None, "codemode", &script)}),
        json!({"type": "tool_execution_start", "toolCallId": "c1/1", "toolName": "bash",
               "args": nested, "parentToolCallId": "c1"}),
        json!({"type": "extension_ui_request", "id": "d2", "method": "input",
               "title": "concierge:permission",
               "placeholder": asked("c1/1", Some("c1"), "bash", &nested)}),
        json!({"type": "tool_execution_end", "toolCallId": "c1/1", "toolName": "bash",
               "result": {"content": [{"type": "text", "text": "done"}]}, "isError": false,
               "parentToolCallId": "c1"}),
        json!({"type": "tool_execution_end", "toolCallId": "c1", "toolName": "codemode",
               "result": {"content": [{"type": "text", "text": "ok"}]}, "isError": false}),
        json!({"type": "agent_settled", "aborted": false}),
    ];
    let lines: Vec<String> = records.iter().map(Value::to_string).collect();
    let mut run = Run::default();

    feed(
        &mut translator,
        &mut run,
        &lines.join("\n"),
        |_| Some(PermissionDecision::allow()),
        |_, _, _| {},
    );

    // The nested call asks, names no call, and leaves no stray tool use or
    // result: its caller reports what it did.
    assert_eq!(
        run.shape(),
        [
            format!("init {MODEL}"),
            "replay run the script".to_owned(),
            "call codemode".to_owned(),
            "ask codemode c1".to_owned(),
            "ask Bash -".to_owned(),
            "result failed=false".to_owned(),
            "end failed=false".to_owned(),
        ]
    );
    let bash = run.events.iter().find_map(|event| match event {
        Event::PermissionRequest(request) if request.tool_name == "Bash" => Some(request),
        _ => None,
    });
    assert_eq!(bash.map(|request| &request.input), Some(&nested));
    let answered: Vec<&str> = run
        .answers()
        .iter()
        .map(|answer| answer["id"].as_str().unwrap())
        .collect();
    assert_eq!(answered, ["d1", "d2"]);
}

#[test]
fn a_question_another_tool_asked_names_no_call() {
    let mut translator = translator();
    translator.user_message("ask from a script");
    let asked = json!({"toolCallId": "c1/1", "parentToolCallId": "c1", "questions": [
        {"question": "Red or blue?", "header": "Color", "multiSelect": false,
         "options": [{"label": "Red", "description": ""}, {"label": "Blue", "description": ""}]}
    ]});

    let run = events(
        &mut translator,
        &[
            started(),
            json!({"type": "agent_start"}),
            json!({"type": "extension_ui_request", "id": "d3", "method": "input",
                   "title": "concierge:question", "placeholder": asked.to_string()}),
        ],
    );

    assert_eq!(
        run.shape(),
        [format!("init {MODEL}"), "question Red or blue?".to_owned()]
    );
    let Some(Event::Question(question)) = run.events.last() else {
        panic!()
    };
    assert_eq!(question.tool_use_id, None);
}

/// A credentials failure preserves the legacy sign-in message and publishes its code.
#[test]
fn a_rejected_key_says_pi_couldnt_sign_in_and_fails_the_turn() {
    let mut translator = translator();
    translator.user_message("hi");

    let run = events(
        &mut translator,
        &[
            started(),
            json!({"type": "agent_start"}),
            json!({"type": "message_start", "message": {"role": "assistant", "content": []}}),
            json!({"type": "message_end", "message": {"role": "assistant", "content": [],
                   "provider": "mistral", "model": "devstral-medium-latest",
                   "usage": {"input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0},
                   "stopReason": "error", "errorMessage": "401 Unauthorized"}}),
            json!({"type": "agent_settled", "aborted": false}),
        ],
    );

    assert_eq!(
        run.shape(),
        [
            format!("init {MODEL}"),
            "message start".to_owned(),
            "replay hi".to_owned(),
            "error text Pi couldn't sign in to mistral: 401 Unauthorized".to_owned(),
            "failure NotSignedIn".to_owned(),
            "end failed=true".to_owned(),
        ]
    );
    let Some(Event::Result(result)) = run.events.last() else {
        panic!()
    };
    assert_eq!(result.errors, ["401 Unauthorized"]);
}

/// An unsolicited abort closes outstanding asks and calls before reporting cancellation.
#[test]
fn the_end_of_a_turn_withdraws_what_still_waits_and_fails_open_calls() {
    let mut translator = translator();
    translator.user_message("go");
    let placeholder = json!({"toolCallId": "c1", "toolName": "read", "input": {"path": "a"}});

    let run = events(
        &mut translator,
        &[
            started(),
            json!({"type": "agent_start"}),
            json!({"type": "tool_execution_start", "toolCallId": "c1", "toolName": "read",
                   "args": {"path": "a"}}),
            json!({"type": "extension_ui_request", "id": "d1", "method": "input",
                   "title": "concierge:permission", "placeholder": placeholder.to_string()}),
            json!({"type": "agent_settled", "aborted": true}),
        ],
    );

    assert_eq!(
        run.shape(),
        [
            format!("init {MODEL}"),
            "call Read".to_owned(),
            "ask Read c1".to_owned(),
            "withdrawn pi-d1".to_owned(),
            "replay go".to_owned(),
            "result failed=true".to_owned(),
            "failure Cancelled { by_hook: false }".to_owned(),
            "end failed=true".to_owned(),
        ]
    );
    assert!(
        translator
            .answer(
                &PermissionRequestId::new("pi-d1".to_owned()),
                &PermissionDecision::allow()
            )
            .is_err()
    );
}

#[test]
fn an_interrupt_before_pi_starts_the_run_aborts_it_when_it_does() {
    let mut translator = translator();
    translator.user_message("go");
    assert_eq!(translator.interrupt(), None);

    let run = events(
        &mut translator,
        &[started(), json!({"type": "agent_start"})],
    );

    // Pi's own queue goes first: abort keeps it.
    assert_eq!(
        run.sent,
        [
            json!({"id": "2", "type": "clear_queue"}),
            json!({"id": "3", "type": "abort"}),
        ]
    );
}

#[test]
fn a_local_abort_drops_what_waited_even_when_pi_settles_unaborted_and_keeps_what_follows() {
    let mut translator = translator();
    translator.user_message("first");
    events(
        &mut translator,
        &[started(), json!({"type": "agent_start"})],
    );
    translator.user_message("second");
    translator.interrupt().unwrap();
    translator.user_message("third");

    let run = events(
        &mut translator,
        &[json!({"type": "agent_settled", "aborted": false})],
    );

    let prompts: Vec<&Value> = run
        .sent
        .iter()
        .filter(|message| message["type"] == "prompt")
        .map(|message| &message["message"])
        .collect();
    assert_eq!(prompts, ["third"]);
}

/// A successful compaction keeps its token counts, and an aborted compaction reports cancellation.
#[test]
fn other_dialogs_are_dismissed_and_a_compaction_reports_what_it_left() {
    let mut translator = translator();

    let run = events(
        &mut translator,
        &[
            json!({"type": "extension_ui_request", "id": "x", "method": "confirm",
                   "title": "Clear session?"}),
            json!({"type": "extension_ui_request", "id": "n", "method": "notify",
                   "message": "hello"}),
            json!({"type": "compaction_end", "reason": "threshold", "aborted": false,
                   "willRetry": false,
                   "result": {"tokensBefore": 150_000, "estimatedTokensAfter": 32_000}}),
            json!({"type": "compaction_end", "reason": "manual", "aborted": true}),
        ],
    );

    assert_eq!(
        run.sent,
        [json!({"type": "extension_ui_response", "id": "x", "cancelled": true})]
    );
    assert_eq!(
        run.shape(),
        ["system compact_boundary", "compaction Cancelled"]
    );
    let Some(Event::System(system)) = run.events.first() else {
        panic!()
    };
    assert_eq!(system.compaction().unwrap().after, Some(32_000));
    assert_eq!(system.extra["compact_metadata"]["pre_tokens"], 150_000);
}

/// A turn that asked "Red or blue?" in the dialog `id`: the translator, what
/// it emitted and the Question.
fn asked_question(id: &str) -> (Translator, Run, QuestionRequest) {
    let mut translator = translator();
    translator.user_message("ask me");
    let asked = json!({"toolCallId": "q1", "questions": [
        {"question": "Red or blue?", "header": "Color", "multiSelect": false,
         "options": [{"label": "Red", "description": ""}, {"label": "Blue", "description": ""}]}
    ]});
    let run = events(
        &mut translator,
        &[
            started(),
            json!({"type": "agent_start"}),
            json!({"type": "extension_ui_request", "id": id, "method": "input",
                   "title": "concierge:question", "placeholder": asked.to_string()}),
        ],
    );
    let Some(Event::Question(question)) = run.events.last() else {
        panic!("{:?}", run.shape())
    };
    let question = question.clone();
    (translator, run, question)
}

#[test]
fn a_declined_question_dismisses_its_dialog() {
    let (mut translator, mut run, question) = asked_question("d2");
    let answered = translator
        .answer(&question.id.clone(), &question.decline())
        .unwrap();
    run.take(answered);

    assert_eq!(
        run.sent,
        [json!({"type": "extension_ui_response", "id": "d2", "cancelled": true})]
    );
}

/// Phase 11, D10: a refused Question answers the dialog with what the
/// model should do instead, and a declined one keeps its bytes.
#[test]
fn a_refused_question_answers_with_its_message() {
    let (mut translator, mut run, question) = asked_question("d3");
    let refused = question.refuse("The user is away; decide it yourself.");
    let answered = translator.answer(&question.id.clone(), &refused).unwrap();
    run.take(answered);

    assert_eq!(
        run.sent,
        [json!({"type": "extension_ui_response", "id": "d3",
                "value": json!({"refused": "The user is away; decide it yourself."}).to_string()})]
    );
}

#[test]
fn numbers_at_their_limit_from_pi_neither_panic_nor_count_as_nothing() {
    let mut run = super::Run::default();
    run.time(&json!({"timestamp": u64::MAX, "durationMs": 1}));
    assert_eq!(run.duration(), 0);
    let usage = super::build::usage(&json!({"input": u64::MAX, "cacheRead": 1, "cacheWrite": 1}));
    assert_eq!(usage.unwrap()["input_tokens"], json!(u64::MAX));
}

/// Translates prompts, queued prompts and Steers only on the wire, keeping replay text intact.
#[test]
fn factory_turns_and_steers_keep_the_public_replay() {
    let mut translator = translator();
    translator.set_factory(vec![
        ("factory:adopt".into(), "skill:factory-adopt".into()),
        ("factory:maintain".into(), "skill:factory-maintain".into()),
    ]);
    let typed = "/factory:adopt\n\n<ensemblr-context>AFK</ensemblr-context>";
    let [Output::Send(first)] = &translator.user_message(typed)[..] else {
        panic!("prompt")
    };
    assert_eq!(
        first["message"],
        "/skill:factory-adopt <ensemblr-context>AFK</ensemblr-context>"
    );
    let (_, steer) = translator
        .steer("/factory:maintain implement https://example.com/1")
        .unwrap();
    assert_eq!(
        steer["message"],
        "/skill:factory-maintain implement https://example.com/1"
    );
    assert!(matches!(&translator.turn, super::Turn::Starting {text, ..} if text == typed));
    translator.steered("/factory:maintain implement https://example.com/1");
    assert_eq!(
        translator.steered.front().map(String::as_str),
        Some("/factory:maintain implement https://example.com/1")
    );
    assert!(matches!(
        translator.user_message("/factory:adopt").as_slice(),
        []
    ));
    assert_eq!(translator.waiting, ["/factory:adopt"]);
    let run = events(
        &mut translator,
        &[
            started(),
            json!({"type":"agent_start"}),
            json!({"type":"message_end","message":{"role":"user","content":"expanded skill body","timestamp":1}}),
            json!({"type":"message_end","message":{"role":"user","content":"expanded steer body","timestamp":2}}),
            json!({"type":"agent_end","messages":[]}),
            json!({"type":"agent_settled","aborted":false}),
        ],
    );
    assert!(run.shape().contains(&format!("replay {typed}")));
    assert!(
        run.shape()
            .contains(&"replay /factory:maintain implement https://example.com/1".to_owned())
    );
    assert!(
        run.sent
            .iter()
            .any(|sent| sent["message"] == "/skill:factory-adopt")
    );
}
