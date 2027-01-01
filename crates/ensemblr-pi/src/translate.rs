//! Pi's RPC records as the [`Event`](ensemblr_harness::Event)s a Claude Code session sends for the
//! same thing, so the daemon's Task actor runs a Pi session as it runs a
//! Claude Code one.
//!
//! The order the actor relies on, and how Pi's records give it:
//!
//! - A turn starts with an [`Event::Init`](ensemblr_harness::Event::Init) (the run's first `agent_start`),
//!   then the replay of what the user sent (its user `message_end`).
//!   Nothing else tells the actor its message was taken. A `prompt` Pi
//!   refused, or ran as an extension's command without the model, gets an
//!   untaken replay instead: Pi kept no message, so it may have no session
//!   file to resume.
//! - Messages sent while a turn runs wait, and start the next turn
//!   together, one per line. A Steer goes into the run (`steer`), and is
//!   replayed when Pi adds it to the conversation (its user
//!   `message_end`). A `prompt` goes out as a follow-up, so one
//!   that meets a run Pi started by itself joins it instead of failing.
//! - A run Pi starts while no turn runs, such as one an extension's
//!   command asks for, is a turn of its own: an [`Event::Init`](ensemblr_harness::Event::Init) with no
//!   replay, then its [`Event::Result`](ensemblr_harness::Event::Result).
//! - A tool call is an assistant `tool_use` (the assistant `message_end`)
//!   before any permission request for it (the extension's
//!   `concierge:permission` dialog, which Pi sends once the tool starts),
//!   and its result a user `tool_result` (`tool_execution_end`). Calls the
//!   turn ended without finishing get a failed result before the turn's
//!   [`Event::Result`](ensemblr_harness::Event::Result).
//! - A call another tool made, such as one in a `codemode` script, has a
//!   `parentToolCallId` and no `tool_use` of its own: its permission
//!   request names no call, and its start and end say nothing more.
//! - Every turn ends with exactly one [`Event::Result`](ensemblr_harness::Event::Result): at
//!   `agent_settled`, which follows every retry, compaction and queued
//!   message of the run, or when Pi refuses the `prompt`.
//! - An assistant message carries its own usage, so the context meter
//!   reads it as it reads Claude's.
//!
//! Nothing here does I/O: [`Translator`] takes what Pi said and returns the
//! events to hand on and the lines to write back.

mod asks;
mod build;
mod calls;
mod failures;
mod messages;
#[cfg(test)]
mod tests;
mod tools;

use std::collections::{HashMap, VecDeque};
use std::mem;

use ensemblr_harness::{
    FailureKind, HarnessFailure, PermissionDecision, PermissionRequestId, RequestIds, SessionError,
    Turns, collect, try_collect,
};
use serde_json::{Value, json};

pub(crate) use ensemblr_harness::Output;
pub(crate) use tools::Paths;

use crate::wire::{self, Incoming};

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
    /// The slash commands each turn's [`Event::Init`](ensemblr_harness::Event::Init) names.
    commands: Vec<String>,
    /// Verified public-to-Pi Factory command aliases.
    factory: Vec<(String, String)>,
    /// The ids of the commands this side sends.
    ids: RequestIds,
    turn: Turn,
    /// Messages sent while a turn runs, for the next turn.
    waiting: Vec<String>,
    /// Steers Pi took, in order, until it adds each to the conversation.
    steered: VecDeque<String>,
    /// An interrupt asked for before Pi started the run.
    interrupt_wanted: bool,
    /// Whether this session asked to abort the turn that runs, so its
    /// aborted end is no failure.
    interrupting: bool,
    /// What the turn that runs said so far.
    run: Run,
    /// How many assistant messages Pi started, which names the next one.
    messages: u64,
    /// The assistant message being written.
    writing: String,
    /// Pi's ids of the tool calls started and not finished, in the order
    /// they started.
    open: Vec<String>,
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
    /// The most recent terminal candidate, published only when Pi settles.
    failure: Option<HarnessFailure>,
    /// Whether Pi tried to recover this turn from a context overflow.
    overflow: bool,
    /// When its first message started and its last one ended, in Unix
    /// milliseconds.
    first: Option<u64>,
    last: Option<u64>,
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
            factory: Vec::new(),
            ids: RequestIds::new(),
            turn: Turn::Idle,
            waiting: Vec::new(),
            steered: VecDeque::new(),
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

    /// Adds the context `windows` of models Pi found since it started.
    pub(crate) fn add_windows(&mut self, windows: HashMap<String, u64>) {
        self.windows.extend(windows);
    }

    /// Sets the verified Factory aliases from a successful command listing.
    pub(crate) fn set_factory(&mut self, aliases: Vec<(String, String)>) {
        self.factory = aliases;
    }

    /// The Factory command `text` opens with that this session has no
    /// verified alias for.
    pub(crate) fn unavailable_command<'a>(&self, text: &'a str) -> Option<&'a str> {
        crate::factory::unavailable(text, &self.factory)
    }

    /// The model the session runs on now.
    pub(crate) fn set_model(&mut self, model: String) {
        self.model = model;
    }

    /// A command for Pi under a fresh id.
    pub(crate) fn command(&mut self, kind: &str, fields: Value) -> (String, Value) {
        let id = self.ids.issue().to_string();
        let command = wire::command(&id, kind, fields);
        (id, command)
    }

    /// The `steer` that adds `text` to the turn that runs, or is starting;
    /// `None` when no turn runs, so the message starts one.
    pub(crate) fn steer(&mut self, text: &str) -> Option<(String, Value)> {
        if self.is_idle() {
            return None;
        }
        Some(self.command(
            "steer",
            json!({"message": crate::factory::message(text, &self.factory, &self.commands)}),
        ))
    }

    /// Pi took the Steer of `text`: it is replayed when Pi adds it to the
    /// conversation, as Claude Code replays a message sent mid-turn.
    pub(crate) fn steered(&mut self, text: &str) {
        self.steered.push_back(text.to_owned());
    }

    /// The `abort` that stops the run, if one runs. A turn Pi hasn't
    /// started yet is aborted as soon as it starts. Messages waiting for
    /// that turn are dropped, however it ends; those sent afterwards wait as
    /// usual.
    pub(crate) fn interrupt(&mut self) -> Option<(String, Value)> {
        match self.turn {
            Turn::Idle => None,
            Turn::Starting { .. } => {
                self.waiting.clear();
                self.interrupt_wanted = true;
                self.interrupting = true;
                None
            }
            Turn::Running { .. } => {
                self.waiting.clear();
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
        try_collect(|out| self.answer_ask(id, decision, out))
    }

    /// Pi's output ended: the calls still open fail, so the history keeps
    /// what Pi said last.
    pub(crate) fn ended(&mut self) -> Vec<Output> {
        collect(|out| self.close_open("Pi stopped before this call finished.", out))
    }

    /// Translates the Pi event named by `kind` and appends its effects from `record` to `out`.
    fn event(&mut self, kind: &str, record: &Value, out: &mut Vec<Output>) {
        match kind {
            "agent_start" => self.run_started(out),
            "message_start" => self.message_started(record, out),
            "message_update" => self.message_update(record, out),
            "message_end" => self.message_ended(record, out),
            "tool_execution_start" if record.get("parentToolCallId").is_none() => {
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
            "auto_retry_start" => self.retry_started(record, out),
            "auto_retry_end" => self.retry_ended(record),
            "compaction_start" | "summarization_retry_scheduled" => {
                self.compaction_started(record, out);
            }
            "compaction_end" => self.compaction_ended(record, out),
            "extension_error" => out.push(Output::Event(failures::extension_warning(record))),
            _ => tracing::trace!(kind, "a pi event with no event"),
        }
    }

    /// Starts what waited for the turn that ended. An abort from this
    /// session already dropped what waited before it.
    fn after_turn(&mut self, out: &mut Vec<Output>) {
        self.interrupt_wanted = false;
        self.interrupting = false;
        self.start_waiting(out);
    }

    /// Appends prompt lifecycle effects from the RPC `command` and `outcome`,
    /// if `id` identifies our pending prompt. A handled extension command may
    /// start its own run later. A refused prompt was never kept by Pi.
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
            Ok(data) if text(data.get("disposition")) == "handled" => {
                self.run_started(out);
                if let Turn::Running { unreplayed } = &mut self.turn
                    && let Some(sent) = unreplayed.take()
                {
                    out.push(Output::Event(build::untaken_replay(&self.session, &sent)));
                }
                self.settled(false, out);
            }
            Ok(_) => {}
            Err(error) => {
                let Turn::Starting { text, .. } = mem::take(&mut self.turn) else {
                    return;
                };
                out.push(Output::Event(build::untaken_replay(&self.session, &text)));
                self.emit_failure(
                    failures::failure(FailureKind::Other, Some(error.clone())),
                    out,
                );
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
                self.after_turn(out);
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
            // As in `PiSession::interrupt`: abort keeps Pi's own queue.
            let (_, clear) = self.command("clear_queue", json!({}));
            out.push(Output::Send(clear));
            let (_, abort) = self.command("abort", json!({}));
            out.push(Output::Send(abort));
        }
    }

    /// The replay of what the user sent, once; after it, of each Steer Pi
    /// took, in order, as Pi adds them to the conversation.
    fn replay(&mut self, out: &mut Vec<Output>) {
        if let Some(sent) = self.unreplayed().or_else(|| self.steered.pop_front()) {
            out.push(Output::Event(build::replay(&self.session, &sent)));
        }
    }

    /// What the user sent to start the turn that runs, until it is
    /// replayed.
    fn unreplayed(&mut self) -> Option<String> {
        match &mut self.turn {
            Turn::Running { unreplayed } => unreplayed.take(),
            _ => None,
        }
    }

    /// Appends the turn's final events to `out` once Pi settles, with `aborted`
    /// indicating a stopped run. Withdraws pending asks, replays any unaccounted
    /// messages, and reports the terminal failure before the result.
    fn settled(&mut self, aborted: bool, out: &mut Vec<Output>) {
        match &self.turn {
            Turn::Idle => return,
            Turn::Starting { .. } => self.run_started(out),
            Turn::Running { .. } => {}
        }
        self.withdraw(None, out);
        if let Some(sent) = self.unreplayed() {
            out.push(Output::Event(build::replay(&self.session, &sent)));
        }
        for sent in mem::take(&mut self.steered) {
            out.push(Output::Event(build::untaken_replay(&self.session, &sent)));
        }
        self.close_open("The turn ended before this call finished.", out);
        let run = mem::take(&mut self.run);
        let duration_ms = run.duration();
        let aborted = aborted || run.was_cancelled();
        let failed = aborted || run.failure.is_some();
        let error = self.finish_failure(run.failure, aborted, run.overflow, out);
        out.push(Output::Event(build::result(
            &self.session,
            build::Ending {
                completed: !failed,
                error,
                text: run.text,
                duration_ms,
                model: &self.model,
                window: self.windows.get(&self.model).copied(),
            },
        )));
        self.turn = Turn::Idle;
        self.after_turn(out);
    }
}

impl Turns for Translator {
    fn is_idle(&self) -> bool {
        matches!(self.turn, Turn::Idle)
    }

    fn waiting(&mut self) -> &mut Vec<String> {
        &mut self.waiting
    }

    /// Sends the translated wire prompt for `text`, retaining its original for replay in `out`.
    /// Follow-up delivery lets a run Pi started itself accept the prompt.
    fn start_turn(&mut self, text: String, out: &mut Vec<Output>) {
        let (request, command) = self.command(
            "prompt",
            json!({"message": crate::factory::message(&text, &self.factory, &self.commands), "streamingBehavior": "followUp"}),
        );
        self.turn = Turn::Starting { request, text };
        out.push(Output::Send(command));
    }
}

impl Run {
    /// Notes when `message` started and ended.
    fn time(&mut self, message: &Value) {
        let Some(start) = message.get("timestamp").and_then(Value::as_u64) else {
            return;
        };
        // Saturating: Pi's numbers are read, not trusted.
        let end = start.saturating_add(
            message
                .get("durationMs")
                .and_then(Value::as_u64)
                .unwrap_or(0),
        );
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

/// The string at `value`, or empty.
fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}
