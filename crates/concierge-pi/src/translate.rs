//! Pi's RPC records as the [`Event`]s a Claude Code session sends for the
//! same thing, so the daemon's Task actor runs a Pi session as it runs a
//! Claude Code one.
//!
//! The order the actor relies on, and how Pi's records give it:
//!
//! - A turn starts with an [`Event::Init`] (the run's first `agent_start`),
//!   then the replay of what the user sent (its user `message_end`).
//!   Nothing else tells the actor its message was taken.
//! - Messages sent while a turn runs wait, and start the next turn
//!   together, one per line.
//! - A tool call is an assistant `tool_use` (the assistant `message_end`)
//!   before any permission request for it (the extension's
//!   `concierge:permission` dialog, which Pi sends once the tool starts),
//!   and its result a user `tool_result` (`tool_execution_end`). Calls the
//!   turn ended without finishing get a failed result before the turn's
//!   [`Event::Result`].
//! - Every turn ends with exactly one [`Event::Result`]: at
//!   `agent_settled`, which follows every retry, compaction and queued
//!   message of the run, or when Pi refuses the `prompt`.
//! - An assistant message carries its own usage, so the context meter
//!   reads it as it reads Claude's.
//!
//! Nothing here does I/O: [`Translator`] takes what Pi said and returns the
//! events to hand on and the lines to write back.

mod asks;
mod build;
#[cfg(test)]
mod tests;
mod tools;

use std::collections::HashMap;
use std::mem;

use concierge_harness::{
    ContentBlock, Delta, Event, Message, PermissionDecision, PermissionRequestId, SessionError,
    StreamEvent,
};
use serde_json::{Map, Value, json};

pub(crate) use tools::Paths;

use crate::wire::{self, Incoming};

/// What a translated record comes to.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "an output lives only until the session hands it on, and most are events"
)]
pub(crate) enum Output {
    /// An event for whoever drives the session.
    Event(Event),
    /// A line to write to Pi.
    Send(Value),
}

/// Pi's protocol state for one session, and what it says as events.
#[derive(Debug)]
pub(crate) struct Translator {
    /// The session's id.
    session: String,
    /// Where tool paths are resolved.
    paths: Paths,
    /// The model the session runs on, `<provider>/<id>`.
    model: String,
    /// Each model's context window, by name.
    windows: HashMap<String, u64>,
    /// The slash commands each turn's [`Event::Init`] names.
    commands: Vec<String>,
    /// The id of the next command this side sends.
    next_id: u64,
    turn: Turn,
    /// Messages sent while a turn runs, for the next turn.
    waiting: Vec<String>,
    /// An interrupt asked for before Pi started the run.
    interrupt_wanted: bool,
    /// Whether this session asked to abort the turn that runs: only then
    /// does an aborted turn drop the messages that waited.
    interrupting: bool,
    /// What the turn that runs said so far.
    run: Run,
    /// How many assistant messages Pi started, which names the next one.
    messages: u64,
    /// The assistant message being written.
    writing: String,
    /// Tool calls started and not finished, in the order they started.
    open: Vec<Open>,
    asks: asks::Asks,
}

/// Where the session's turn is.
#[derive(Debug, Default)]
enum Turn {
    /// No turn runs.
    #[default]
    Idle,
    /// `prompt` went out with `text` under the command id `request`.
    Starting { request: String, text: String },
    /// A run goes on; `unreplayed` is what the user sent until Pi took it.
    Running { unreplayed: Option<String> },
}

/// What a turn said so far.
#[derive(Debug, Default)]
struct Run {
    /// Its last answer.
    text: Option<String>,
    /// The error its last failed request reported.
    error: Option<String>,
    /// When its first message started and its last one ended, in Unix
    /// milliseconds.
    first: Option<u64>,
    last: Option<u64>,
}

/// A tool call whose result hasn't come.
#[derive(Debug, Clone)]
struct Open {
    /// Pi's id for the call.
    call: String,
}

impl Translator {
    /// A translator for the session `session`, whose tools resolve paths
    /// with `paths`.
    pub(crate) fn new(session: String, paths: Paths) -> Self {
        Self {
            session,
            paths,
            model: String::new(),
            windows: HashMap::new(),
            commands: Vec::new(),
            next_id: 1,
            turn: Turn::Idle,
            waiting: Vec::new(),
            interrupt_wanted: false,
            interrupting: false,
            run: Run::default(),
            messages: 0,
            writing: String::new(),
            open: Vec::new(),
            asks: asks::Asks::default(),
        }
    }

    /// The session Pi started on `model`, with each model's context window
    /// and the slash commands it offers.
    pub(crate) fn attach(
        &mut self,
        model: String,
        windows: HashMap<String, u64>,
        commands: Vec<String>,
    ) {
        self.model = model;
        self.windows = windows;
        self.commands = commands;
    }

    /// The model the session runs on now.
    pub(crate) fn set_model(&mut self, model: String) {
        self.model = model;
    }

    /// A command for Pi under a fresh id.
    pub(crate) fn command(&mut self, kind: &str, fields: Value) -> (String, Value) {
        let id = self.next_id.to_string();
        self.next_id += 1;
        let command = wire::command(&id, kind, fields);
        (id, command)
    }

    /// The user sent `text`: it starts a turn, or waits for the one that
    /// runs.
    pub(crate) fn user_message(&mut self, text: &str) -> Vec<Output> {
        let mut out = Vec::new();
        if matches!(self.turn, Turn::Idle) {
            self.start_turn(text.to_owned(), &mut out);
        } else {
            self.waiting.push(text.to_owned());
        }
        out
    }

    /// The `abort` that stops the run, if one runs. A turn Pi hasn't
    /// started yet is aborted as soon as it starts.
    pub(crate) fn interrupt(&mut self) -> Option<(String, Value)> {
        match self.turn {
            Turn::Idle => None,
            Turn::Starting { .. } => {
                self.interrupt_wanted = true;
                self.interrupting = true;
                None
            }
            Turn::Running { .. } => {
                self.interrupting = true;
                Some(self.command("abort", json!({})))
            }
        }
    }

    /// What Pi said, as events and answers.
    pub(crate) fn incoming(&mut self, incoming: Incoming) -> Vec<Output> {
        let mut out = Vec::new();
        match incoming {
            Incoming::Response {
                id,
                command,
                outcome,
            } => self.response(id.as_deref(), &command, outcome, &mut out),
            Incoming::Dialog {
                id,
                method,
                title,
                placeholder,
            } => self.dialog(&id, &method, &title, &placeholder, &mut out),
            Incoming::Notice { method } => {
                tracing::trace!(method, "an extension's notice with no event");
            }
            Incoming::Event { kind, record } => self.event(&kind, &record, &mut out),
        }
        out
    }

    /// Answers the permission request or Questions `id`.
    ///
    /// # Errors
    ///
    /// [`SessionError::UnknownPermissionRequest`] when nothing waits under
    /// `id`: it was answered, or the turn ended.
    pub(crate) fn answer(
        &mut self,
        id: &PermissionRequestId,
        decision: &PermissionDecision,
    ) -> Result<Vec<Output>, SessionError> {
        let mut out = Vec::new();
        self.answer_ask(id, decision, &mut out)?;
        Ok(out)
    }

    /// Pi's output ended: the calls still open fail, so the history keeps
    /// what Pi said last.
    pub(crate) fn ended(&mut self) -> Vec<Output> {
        let mut out = Vec::new();
        self.close_open("Pi stopped before this call finished.", &mut out);
        out
    }

    fn event(&mut self, kind: &str, record: &Value, out: &mut Vec<Output>) {
        match kind {
            "agent_start" => self.run_started(out),
            "message_start" => self.message_started(record, out),
            "message_update" => self.message_update(record, out),
            "message_end" => self.message_ended(record, out),
            "tool_execution_start" => {
                let call = text(record.get("toolCallId"));
                let name = text(record.get("toolName"));
                let input = record.get("args").cloned().unwrap_or(json!({}));
                self.call(call, name, &input, out);
            }
            "tool_execution_end" => self.tool_ended(record, out),
            "agent_settled" => {
                let aborted = record.get("aborted").and_then(Value::as_bool) == Some(true);
                self.settled(aborted, out);
            }
            "compaction_end" => {
                let result = record.get("result").filter(|result| !result.is_null());
                let aborted = record.get("aborted").and_then(Value::as_bool) == Some(true);
                if let (Some(result), false) = (result, aborted) {
                    let tokens = |field: &str| result.get(field).and_then(Value::as_u64);
                    out.push(Output::Event(build::compact_boundary(
                        tokens("tokensBefore"),
                        tokens("estimatedTokensAfter"),
                    )));
                }
            }
            "extension_error" => tracing::warn!(
                extension = text(record.get("extensionPath")),
                event = text(record.get("event")),
                error = text(record.get("error")),
                "a Pi extension failed",
            ),
            _ => tracing::trace!(kind, "a pi event with no event"),
        }
    }

    fn start_turn(&mut self, text: String, out: &mut Vec<Output>) {
        let (request, command) = self.command("prompt", json!({"message": text}));
        self.turn = Turn::Starting { request, text };
        out.push(Output::Send(command));
    }

    /// Starts a turn on every message that waited, one per line.
    fn start_waiting(&mut self, out: &mut Vec<Output>) {
        if !self.waiting.is_empty() {
            let text = mem::take(&mut self.waiting).join("\n");
            self.start_turn(text, out);
        }
    }

    /// What waited for the turn that ended: dropped when this session
    /// aborted it, as Claude Code drops it and the daemon holds what came
    /// after; started otherwise.
    fn after_turn(&mut self, aborted: bool, out: &mut Vec<Output>) {
        self.interrupt_wanted = false;
        if mem::take(&mut self.interrupting) && aborted {
            self.waiting.clear();
        } else {
            self.start_waiting(out);
        }
    }

    fn response(
        &mut self,
        id: Option<&str>,
        command: &str,
        outcome: Result<Value, String>,
        out: &mut Vec<Output>,
    ) {
        let ours =
            matches!(&self.turn, Turn::Starting { request, .. } if Some(request.as_str()) == id);
        if command != "prompt" || !ours {
            if let Err(error) = outcome {
                tracing::debug!(command, error, "pi refused a command");
            }
            return;
        }
        match outcome {
            // An extension's command ran without the model: the turn is
            // over as soon as it started.
            Ok(data) if text(data.get("disposition")) == "handled" => {
                self.run_started(out);
                self.settled(false, out);
            }
            Ok(_) => {}
            Err(error) => {
                let Turn::Starting { text, .. } = mem::take(&mut self.turn) else {
                    return;
                };
                // The replay says the message was taken, so it doesn't wait
                // for a turn that never comes.
                out.push(Output::Event(build::replay(&self.session, &text)));
                self.signed_out(&error, out);
                out.push(Output::Event(build::result(
                    &self.session,
                    build::Ending {
                        completed: false,
                        error: Some(format!("Pi couldn't start the turn: {error}")),
                        text: None,
                        duration_ms: 0,
                        model: &self.model,
                        window: self.windows.get(&self.model).copied(),
                    },
                )));
                self.after_turn(true, out);
            }
        }
    }

    /// A run started: the turn's start, unless it already started.
    fn run_started(&mut self, out: &mut Vec<Output>) {
        let unreplayed = match mem::take(&mut self.turn) {
            Turn::Running { unreplayed } => {
                // Another run of the same turn, after a retry or a
                // compaction.
                self.turn = Turn::Running { unreplayed };
                return;
            }
            Turn::Starting { text, .. } => Some(text),
            // A run nobody here asked for, such as one an extension
            // started.
            Turn::Idle => None,
        };
        self.turn = Turn::Running { unreplayed };
        self.run = Run::default();
        out.push(Output::Event(build::init(
            &self.session,
            &self.paths.working_directory.to_string_lossy(),
            &self.model,
            &self.commands,
        )));
        if mem::take(&mut self.interrupt_wanted) {
            let (_, abort) = self.command("abort", json!({}));
            out.push(Output::Send(abort));
        }
    }

    /// The replay of what the user sent, once.
    fn replay(&mut self, out: &mut Vec<Output>) {
        if let Turn::Running { unreplayed } = &mut self.turn
            && let Some(sent) = unreplayed.take()
        {
            out.push(Output::Event(build::replay(&self.session, &sent)));
        }
    }

    fn message_started(&mut self, record: &Value, out: &mut Vec<Output>) {
        let message = record.get("message").unwrap_or(&Value::Null);
        if text(message.get("role")) != "assistant" || matches!(self.turn, Turn::Idle) {
            return;
        }
        self.messages += 1;
        self.writing = format!("pi-{}-{}", self.session, self.messages);
        let start = StreamEvent::MessageStart {
            message: Message {
                id: self.writing.clone(),
                model: self.model.clone(),
                content: Vec::new(),
                stop_reason: None,
                extra: Map::new(),
            },
            extra: Map::new(),
        };
        out.push(Output::Event(build::partial(&self.session, start)));
    }

    /// More of the answer being written. Only text streams: the daemon
    /// shows nothing else while it's written.
    fn message_update(&self, record: &Value, out: &mut Vec<Output>) {
        let update = record.get("assistantMessageEvent").unwrap_or(&Value::Null);
        let index = update
            .get("contentIndex")
            .and_then(Value::as_u64)
            .and_then(|index| usize::try_from(index).ok())
            .unwrap_or(0);
        let event = match text(update.get("type")) {
            "text_start" => StreamEvent::ContentBlockStart {
                index,
                content_block: ContentBlock::text(""),
                extra: Map::new(),
            },
            "text_delta" => {
                let delta = text(update.get("delta"));
                if delta.is_empty() {
                    return;
                }
                StreamEvent::ContentBlockDelta {
                    index,
                    delta: Delta::Text {
                        text: delta.to_owned(),
                        extra: Map::new(),
                    },
                    extra: Map::new(),
                }
            }
            _ => return,
        };
        out.push(Output::Event(build::partial(&self.session, event)));
    }

    fn message_ended(&mut self, record: &Value, out: &mut Vec<Output>) {
        let message = record.get("message").unwrap_or(&Value::Null);
        self.run.time(message);
        match text(message.get("role")) {
            "user" => self.replay(out),
            "assistant" => self.answered(message, out),
            // Tool results come with `tool_execution_end`; system,
            // custom, bash and summary messages aren't the conversation's.
            _ => {}
        }
    }

    /// A complete assistant message: its text, thinking and tool calls.
    fn answered(&mut self, message: &Value, out: &mut Vec<Output>) {
        let provider = text(message.get("provider"));
        let model = text(message.get("model"));
        if !provider.is_empty() && !model.is_empty() {
            self.model = format!("{provider}/{model}");
        }
        let mut content = Vec::new();
        let mut said = Vec::new();
        let mut calls = Vec::new();
        for block in message
            .get("content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match text(block.get("type")) {
                "text" => {
                    let written = text(block.get("text"));
                    if !written.trim().is_empty() {
                        said.push(written.to_owned());
                        content.push(ContentBlock::text(written));
                    }
                }
                "thinking" => {
                    let thought = text(block.get("thinking"));
                    let redacted = block.get("redacted").and_then(Value::as_bool) == Some(true);
                    if !redacted && !thought.trim().is_empty() {
                        content.push(ContentBlock::Thinking {
                            thinking: thought.to_owned(),
                            extra: Map::new(),
                        });
                    }
                }
                "toolCall" => {
                    let call = text(block.get("id")).to_owned();
                    let input = block.get("arguments").cloned().unwrap_or(json!({}));
                    let (tool, input) =
                        tools::translate(text(block.get("name")), &input, &self.paths);
                    calls.push(call.clone());
                    content.push(ContentBlock::ToolUse {
                        id: call,
                        name: tool,
                        input,
                        extra: Map::new(),
                    });
                }
                _ => {}
            }
        }
        if !said.is_empty() {
            self.run.text = Some(said.join("\n\n"));
        }
        if text(message.get("stopReason")) == "error" {
            let error = text(message.get("errorMessage"));
            self.run.error = Some(if error.is_empty() {
                "The model's request failed.".to_owned()
            } else {
                error.to_owned()
            });
            self.signed_out(error, out);
        } else {
            // A retry that went through clears the failure before it.
            self.run.error = None;
        }
        if content.is_empty() {
            return;
        }
        for call in calls {
            if !self.is_open(&call) {
                self.open.push(Open { call });
            }
        }
        let usage = message.get("usage").and_then(build::usage);
        let answer = build::assistant(&self.session, &self.writing, &self.model, content, usage);
        out.push(Output::Event(Event::Assistant(answer)));
    }

    /// The message that says a provider rejected Pi's credentials, when
    /// `error` says so.
    fn signed_out(&self, error: &str, out: &mut Vec<Output>) {
        if !rejected_credentials(error) {
            return;
        }
        let provider = self
            .model
            .split_once('/')
            .map_or("its provider", |(provider, _)| provider);
        out.push(Output::Event(build::not_signed_in(
            &self.session,
            &self.model,
            &format!("Pi couldn't sign in to {provider}: {error}"),
        )));
    }

    fn is_open(&self, call: &str) -> bool {
        self.open.iter().any(|open| open.call == call)
    }

    /// Starts the call `call` of Pi's tool `name`, unless it started
    /// already with its assistant message.
    fn call(&mut self, call: &str, name: &str, input: &Value, out: &mut Vec<Output>) {
        if call.is_empty() || self.is_open(call) {
            return;
        }
        let (tool, input) = tools::translate(name, input, &self.paths);
        self.open.push(Open {
            call: call.to_owned(),
        });
        out.push(Output::Event(build::tool_use(
            &self.session,
            &self.model,
            call,
            &tool,
            input,
        )));
    }

    fn tool_ended(&mut self, record: &Value, out: &mut Vec<Output>) {
        let call = text(record.get("toolCallId"));
        // A dialog still open for it was dismissed when the tool ended.
        self.withdraw(Some(call), out);
        let failed = record.get("isError").and_then(Value::as_bool) == Some(true);
        let content = result_text(record.pointer("/result/content"));
        self.finish(call, content.into(), failed, out);
    }

    /// The result of the open call `call`. A call that isn't open was
    /// never handed on, so its result isn't either.
    fn finish(&mut self, call: &str, content: Value, failed: bool, out: &mut Vec<Output>) {
        let Some(index) = self.open.iter().position(|open| open.call == call) else {
            return;
        };
        self.open.remove(index);
        out.push(Output::Event(build::tool_result(
            &self.session,
            call,
            content,
            failed,
        )));
    }

    /// Fails every call still open, with `why`.
    fn close_open(&mut self, why: &str, out: &mut Vec<Output>) {
        for open in mem::take(&mut self.open) {
            out.push(Output::Event(build::tool_result(
                &self.session,
                &open.call,
                why.into(),
                true,
            )));
        }
    }

    /// Pi won't go on by itself: the turn ends.
    fn settled(&mut self, aborted: bool, out: &mut Vec<Output>) {
        match &self.turn {
            Turn::Idle => return,
            Turn::Starting { .. } => self.run_started(out),
            Turn::Running { .. } => {}
        }
        self.withdraw(None, out);
        self.replay(out);
        self.close_open("The turn ended before this call finished.", out);
        let run = mem::take(&mut self.run);
        let duration_ms = run.duration();
        let error = run.error.filter(|_| !aborted);
        out.push(Output::Event(build::result(
            &self.session,
            build::Ending {
                completed: !aborted && error.is_none(),
                error,
                text: run.text,
                duration_ms,
                model: &self.model,
                window: self.windows.get(&self.model).copied(),
            },
        )));
        self.turn = Turn::Idle;
        self.after_turn(aborted, out);
    }
}

impl Run {
    /// Notes when `message` started and ended.
    fn time(&mut self, message: &Value) {
        let Some(start) = message.get("timestamp").and_then(Value::as_u64) else {
            return;
        };
        let end = start
            + message
                .get("durationMs")
                .and_then(Value::as_u64)
                .unwrap_or(0);
        self.first = Some(self.first.map_or(start, |first| first.min(start)));
        self.last = Some(self.last.map_or(end, |last| last.max(end)));
    }

    fn duration(&self) -> u64 {
        match (self.first, self.last) {
            (Some(first), Some(last)) => last.saturating_sub(first),
            _ => 0,
        }
    }
}

/// Whether an error says the provider rejected Pi's credentials, or Pi
/// has none for it.
fn rejected_credentials(error: &str) -> bool {
    let error = error.to_lowercase();
    ["401", "unauthorized", "api key", "api_key"]
        .iter()
        .any(|sign| error.contains(sign))
}

/// A tool result's text blocks, joined; an image is only noted.
fn result_text(content: Option<&Value>) -> String {
    let parts: Vec<String> = content
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|block| match text(block.get("type")) {
            "text" => Some(text(block.get("text")).to_owned()),
            "image" => Some(format!("[an image, {}]", text(block.get("mimeType")))),
            _ => None,
        })
        .collect();
    parts.join("\n")
}

/// The string at `value`, or empty.
fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}
