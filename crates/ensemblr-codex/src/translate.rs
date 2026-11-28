//! Codex's notifications and requests as the [`Event`]s a Claude Code
//! session sends for the same thing, so the daemon's Task actor runs a
//! Codex thread as it runs a Claude Code session.
//!
//! The order the actor relies on, and how Codex's messages give it:
//!
//! - A turn starts with an [`Event::Init`], then the replay of what the
//!   user sent (`turn/started`). Nothing else tells the actor its message
//!   was taken.
//! - Messages sent while a turn runs wait, and start the next turn
//!   together, one per line. A Steer goes into the turn that runs
//!   (`turn/steer`) and is replayed once Codex takes it.
//! - Each replay names the thread's turn before it as its branch point,
//!   which `thread/fork` keeps up to.
//! - A tool call is an assistant `tool_use` before any permission request
//!   for it (`item/started`), and its result a user `tool_result`
//!   (`item/completed`). Calls the turn ended without finishing get a
//!   failed result before the turn's [`Event::Result`].
//! - Every turn ends with exactly one [`Event::Result`] (`turn/completed`,
//!   or a `turn/start` Codex refused).
//! - An answer is held until the next message, so the token count Codex
//!   sends right after it rides on it for the context meter.
//!
//! Nothing here does I/O: [`Translator`] takes what Codex said and returns
//! the events to hand on and the lines to write back.

mod asks;
mod build;
mod failures;
mod goal;
#[cfg(test)]
mod image_tests;
mod items;
mod limits;
mod shell;
#[cfg(test)]
mod skill_tests;
#[cfg(test)]
mod steering_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod turn_end_tests;

use std::collections::HashMap;
use std::mem;
use std::time::Duration;

use ensemblr_base::ThinkingLevel;
use ensemblr_harness::{
    AssistantMessage, BRANCH_POINT, Event, FailureKind, HarnessFailure, McpServer,
    PermissionDecision, PermissionRequestId, RequestIds, SessionError, Turns, collect, try_collect,
};
use serde_json::{Value, json};
use tokio::time::Instant;

pub(crate) use ensemblr_harness::Output;

use crate::options::Skill;
use crate::wire::{self, Incoming};

/// Codex's protocol state for one thread, and what it says as events.
#[derive(Debug)]
pub(crate) struct Translator {
    /// The thread's id, which is the session's.
    thread: String,
    /// The skills a `/<name>` line of a message loads.
    skills: Vec<Skill>,
    /// The model the next turn runs on.
    model: String,
    /// The reasoning effort the next turn runs at, or Codex's default.
    effort: Option<ThinkingLevel>,
    /// The `sandboxPolicy` every turn starts with.
    sandbox: Value,
    /// The ids of the requests this side sends.
    ids: RequestIds,
    turn: Turn,
    /// The last turn the thread holds: where a branch at the next prompt
    /// forks (`thread/fork`'s `lastTurnId`).
    previous_turn: Option<String>,
    /// Messages sent while a turn runs, for the next turn.
    waiting: Vec<String>,
    /// An interrupt asked for before Codex said which turn runs.
    interrupt_wanted: bool,
    /// Whether this session asked to interrupt the turn that runs: only
    /// then does an interrupted turn drop the messages that waited.
    interrupting: bool,
    /// How many tokens the conversation took at the last request.
    used: Option<u64>,
    /// The model's context window, as Codex said.
    window: Option<u64>,
    /// The last answer, held for the token count that follows it.
    held: Option<AssistantMessage>,
    /// The turn's final answer so far.
    final_text: Option<String>,
    /// The MCP servers Codex started, by name, and how each is doing.
    mcp_servers: Vec<McpServer>,
    /// The first final error notification of the active turn, kept until completion.
    final_error: Option<FinalError>,
    /// Whether an account update in this turn reports credit or spend exhaustion.
    billing_limit: bool,
    /// Tool calls started and not finished, in the order they started.
    open: Vec<Open>,
    /// The calls each file change item was split into.
    file_calls: HashMap<String, Vec<(String, String, Value)>>,
    /// The `Agent` call each Subagent's thread runs under.
    children: HashMap<String, String>,
    /// The last thing each Subagent's thread said.
    child_text: HashMap<String, String>,
    asks: asks::Asks,
}

/// How long Codex has to deliver completion and its additional details after a final error.
const FINAL_ERROR_GRACE: Duration = Duration::from_secs(2);

/// A final error awaiting Codex's completion notification.
#[derive(Debug)]
struct FinalError {
    failure: HarnessFailure,
    deadline: Instant,
}

/// Where the thread's turn is.
#[derive(Debug, Default)]
enum Turn {
    /// No turn runs.
    #[default]
    Idle,
    /// `turn/start` went out with `text`; `id` once Codex answered it.
    Starting {
        request: u64,
        text: String,
        id: Option<String>,
    },
    /// The turn `id` runs.
    Running { id: String },
}

impl Turn {
    /// The current turn's id, once Codex has named it.
    fn id(&self) -> Option<&str> {
        match self {
            Self::Running { id } | Self::Starting { id: Some(id), .. } => Some(id),
            Self::Starting { id: None, .. } | Self::Idle => None,
        }
    }
}

/// A tool call whose result hasn't come.
#[derive(Debug, Clone)]
struct Open {
    /// The call's id: Codex's item id, with a suffix for one file of many.
    call: String,
    /// The `Agent` call of the Subagent that made it, if one did.
    parent: Option<String>,
    /// The tool's name as the daemon knows it.
    tool: String,
    /// Its arguments.
    input: Value,
}

impl Translator {
    /// A translator whose turns start with `effort` and `sandbox`, for a
    /// thread [`Translator::attach`] names once Codex made it.
    pub(crate) fn new(effort: Option<ThinkingLevel>, sandbox: Value) -> Self {
        Self {
            thread: String::new(),
            skills: Vec::new(),
            model: String::new(),
            effort,
            sandbox,
            ids: RequestIds::new(),
            turn: Turn::Idle,
            previous_turn: None,
            waiting: Vec::new(),
            interrupt_wanted: false,
            interrupting: false,
            used: None,
            window: None,
            held: None,
            final_text: None,
            mcp_servers: Vec::new(),
            final_error: None,
            billing_limit: false,
            open: Vec::new(),
            file_calls: HashMap::new(),
            children: HashMap::new(),
            child_text: HashMap::new(),
            asks: asks::Asks::default(),
        }
    }

    /// The thread Codex started or resumed, on `model`.
    pub(crate) fn attach(&mut self, thread: String, model: String) {
        self.thread = thread;
        self.model = model;
    }

    /// The last turn of the thread Codex resumed or forked, from its
    /// answer's `thread.turns`.
    pub(crate) fn set_previous_turn(&mut self, turn: Option<String>) {
        self.previous_turn = turn;
    }

    /// The skills Codex listed, which the composer offers as commands.
    pub(crate) fn set_skills(&mut self, skills: Vec<Skill>) {
        self.skills = skills;
    }

    /// What a turn or a Steer sends for `text`: the text, then each listed
    /// skill a line of it names as `/<name>`, as Codex's own TUI sends a
    /// `$<name>` mention. Codex loads a `skill` input's `SKILL.md` into the
    /// turn; the text goes as written. A line, not only the first: the
    /// daemon may put its preamble before what the user typed.
    fn input(&self, text: &str) -> Value {
        let named = text.lines().filter_map(|line| {
            let name = line
                .trim_start()
                .strip_prefix('/')?
                .split_whitespace()
                .next()?;
            self.skills.iter().find(|skill| skill.name == name)
        });
        let mut skills: Vec<&Skill> = Vec::new();
        for skill in named {
            if !skills.contains(&skill) {
                skills.push(skill);
            }
        }
        let text = json!({"type": "text", "text": text, "text_elements": []});
        let skills = skills
            .into_iter()
            .map(|skill| json!({"type": "skill", "name": skill.name, "path": skill.path}));
        Value::Array(std::iter::once(text).chain(skills).collect())
    }

    /// The `turn/steer` that adds `text` to the turn that runs; `None` when
    /// no turn runs, so the message starts one as any other does.
    ///
    /// # Errors
    ///
    /// [`SessionError::Refused`] while Codex hasn't started the turn it was
    /// asked for: there is nothing to steer yet.
    pub(crate) fn steer(&mut self, text: &str) -> Result<Option<(u64, Value)>, SessionError> {
        let turn = match &self.turn {
            Turn::Idle => return Ok(None),
            Turn::Starting { .. } => {
                return Err(SessionError::Refused(
                    "Codex hasn't started the turn yet".to_owned(),
                ));
            }
            Turn::Running { id } => id.clone(),
        };
        let params = json!({
            "threadId": self.thread,
            "expectedTurnId": turn,
            "input": self.input(text),
        });
        Ok(Some(self.request("turn/steer", params)))
    }

    /// Codex took the Steer of `text` into the turn that runs: its replay,
    /// as Claude Code replays a message sent mid-turn.
    pub(crate) fn steered(&self, text: &str) -> Event {
        self.replay(text)
    }

    /// The replay of `text`, naming the thread's last turn before it as
    /// where a branch at it forks.
    fn replay(&self, text: &str) -> Event {
        let mut replay = build::replay(&self.thread, text);
        if let (Event::User(message), Some(turn)) = (&mut replay, &self.previous_turn) {
            message
                .extra
                .insert(BRANCH_POINT.to_owned(), turn.as_str().into());
        }
        replay
    }

    /// The thread's id.
    pub(crate) fn thread(&self) -> &str {
        &self.thread
    }

    /// A request for Codex under a fresh id.
    pub(crate) fn request(&mut self, method: &str, params: Value) -> (u64, Value) {
        let id = self.ids.issue();
        (id, wire::request(id, method, params))
    }

    /// The model the next turn runs on.
    pub(crate) fn set_model(&mut self, model: String) {
        self.model = model;
    }

    /// The reasoning effort the next turn runs at.
    pub(crate) const fn set_effort(&mut self, effort: ThinkingLevel) {
        self.effort = Some(effort);
    }

    /// The request that interrupts the turn that runs, if Codex has said
    /// which one. One still starting is interrupted as soon as it has.
    pub(crate) fn interrupt(&mut self) -> Option<(u64, Value)> {
        let turn = match &self.turn {
            Turn::Running { id } | Turn::Starting { id: Some(id), .. } => id.clone(),
            Turn::Starting { id: None, .. } => {
                self.interrupt_wanted = true;
                self.interrupting = true;
                return None;
            }
            Turn::Idle => return None,
        };
        self.interrupting = true;
        let params = json!({"threadId": self.thread, "turnId": turn});
        Some(self.request("turn/interrupt", params))
    }

    /// What Codex said, as events and answers.
    pub(crate) fn incoming(&mut self, incoming: Incoming) -> Vec<Output> {
        let mut out = Vec::new();
        if let Incoming::Notification { method, params } = &incoming
            && method == "thread/tokenUsage/updated"
            && self.is_main(params)
        {
            self.token_usage(params);
        }
        self.flush(&mut out);
        match incoming {
            Incoming::Notification { method, params } => {
                self.notification(&method, &params, &mut out);
            }
            Incoming::Request { id, method, params } => {
                self.server_request(&id, &method, &params, &mut out);
            }
            Incoming::Response { id, outcome } => self.response(&id, outcome, &mut out),
        }
        out
    }

    /// Answers the permission request or Questions `id`.
    ///
    /// # Errors
    ///
    /// [`SessionError::UnknownPermissionRequest`] when nothing waits under
    /// `id`: it was answered, or Codex withdrew it.
    pub(crate) fn answer(
        &mut self,
        id: &PermissionRequestId,
        decision: &PermissionDecision,
    ) -> Result<Vec<Output>, SessionError> {
        try_collect(|out| {
            self.flush(out);
            self.answer_ask(id, decision, out)
        })
    }

    /// Whether the notification names this Session’s attached thread.
    pub(crate) fn is_main(&self, params: &Value) -> bool {
        params.get("threadId").and_then(Value::as_str) == Some(self.thread.as_str())
    }

    /// Where a message about `params`'s thread goes: `Some(None)` for the
    /// thread itself, `Some(Some(call))` for a Subagent's, and `None` for a
    /// thread this session doesn't know.
    #[expect(
        clippy::option_option,
        reason = "the outer says whether the thread is known, the inner whose it is"
    )]
    fn parent_of(&self, params: &Value) -> Option<Option<String>> {
        let thread = params.get("threadId").and_then(Value::as_str)?;
        if thread == self.thread {
            return Some(None);
        }
        self.children.get(thread).cloned().map(Some)
    }

    /// Translates a server notification and appends its events to `out`.
    fn notification(&mut self, method: &str, params: &Value, out: &mut Vec<Output>) {
        let main = self.is_main(params);
        match method {
            "thread/goal/updated" if main => {
                if let Some(goal) = params.get("goal").and_then(goal::read) {
                    out.push(Output::Event(Event::Goal(Some(goal))));
                }
            }
            "thread/goal/cleared" if main => out.push(Output::Event(Event::Goal(None))),
            "turn/started" if main => self.turn_started(params, out),
            "turn/completed" if main => self.turn_completed(params, out),
            "item/started" => self.item_started(params, out),
            "item/completed" => self.item_completed(params, out),
            "item/agentMessage/delta" if main => self.delta(params, out),
            "mcpServer/startupStatus/updated"
                if main || params.get("threadId").is_none_or(Value::is_null) =>
            {
                self.mcp_started(params);
            }
            "serverRequest/resolved" => self.resolved(params, out),
            "account/rateLimits/updated" => {
                if !self.is_idle() {
                    self.billing_limit =
                        limits::billing_limit(params).unwrap_or(self.billing_limit);
                }
                out.extend(limits::rate_limits(params).into_iter().map(Output::Event));
            }
            "error" if main => self.error_notification(params, out),
            "configWarning" | "deprecationNotice" | "hook/completed"
                if method != "hook/completed" || main =>
            {
                out.extend(failures::warning(method, params).map(Output::Event));
            }
            _ => tracing::trace!(method, "a codex notification with no event"),
        }
    }

    fn token_usage(&mut self, params: &Value) {
        let usage = params.get("tokenUsage");
        if let Some(window) = usage
            .and_then(|usage| usage.get("modelContextWindow"))
            .and_then(Value::as_u64)
            .filter(|window| *window > 0)
        {
            self.window = Some(window);
        }
        let used = usage
            .and_then(|usage| usage.pointer("/last/inputTokens"))
            .and_then(Value::as_u64)
            .filter(|used| *used > 0);
        if used.is_some() {
            self.used = used;
        }
        if let (Some(held), Some(used)) = (self.held.as_mut(), used) {
            held.message
                .extra
                .insert("usage".to_owned(), json!({"input_tokens": used}));
        }
        if let (Some(held), Some(window)) = (self.held.as_mut(), self.window) {
            held.set_context_window(window);
        }
    }

    /// Flushes the held answer, closes open calls and completes a pending
    /// final error when Codex's output ends.
    pub(crate) fn ended(&mut self) -> Vec<Output> {
        if self.final_error.is_some() {
            self.waiting.clear();
            return self.finish_final_error();
        }
        collect(|out| {
            self.flush(out);
            self.close_open("Codex stopped before this call finished.", out);
        })
    }

    /// The deadline for completing a final error without a notification from Codex.
    pub(crate) fn final_error_deadline(&self) -> Option<Instant> {
        self.final_error.as_ref().map(|error| error.deadline)
    }

    /// Completes the pending final error when no completion arrives by the deadline or EOF.
    pub(crate) fn finish_final_error(&mut self) -> Vec<Output> {
        if self.final_error.is_none() {
            return Vec::new();
        }
        collect(|out| {
            self.flush(out);
            self.finish_turn("failed", &Value::Null, out);
        })
    }

    /// Hands on the held answer.
    fn flush(&mut self, out: &mut Vec<Output>) {
        if let Some(held) = self.held.take() {
            out.push(Output::Event(Event::Assistant(held)));
        }
    }

    /// Records the latest startup status for a server named in `params`, including its diagnostic.
    fn mcp_started(&mut self, params: &Value) {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return;
        };
        let status = match text(params.get("status")) {
            "ready" => "connected",
            "starting" => "pending",
            "failed" if text(params.get("failureReason")) == "reauthenticationRequired" => {
                "needs-auth"
            }
            other => other,
        };
        let extra = params
            .get("error")
            .filter(|error| error.is_string())
            .map(|error| ("error".to_owned(), error.clone()))
            .into_iter()
            .collect();
        let server = McpServer {
            name: name.to_owned(),
            status: status.to_owned(),
            extra,
        };
        match self.mcp_servers.iter_mut().find(|known| known.name == name) {
            Some(entry) => *entry = server,
            None => self.mcp_servers.push(server),
        }
    }

    /// Reads an error from `params` for the active turn, appends retries to
    /// `out`, and retains the first final error for completion.
    fn error_notification(&mut self, params: &Value, out: &mut Vec<Output>) {
        let turn_id = params.get("turnId").and_then(Value::as_str);
        let current = turn_id.is_some() && turn_id == self.turn.id();
        let Some(error) = params.get("error").filter(|_| current) else {
            return;
        };
        match params.get("willRetry").and_then(Value::as_bool) {
            Some(true) => out.push(Output::Event(failures::retry(failures::turn_error(error)))),
            Some(false) if self.final_error.is_none() => {
                self.final_error = Some(FinalError {
                    failure: failures::turn_error(error),
                    deadline: Instant::now() + FINAL_ERROR_GRACE,
                });
            }
            _ => {}
        }
    }

    /// Folds the response for request `id` into the pending turn and appends recovery events.
    fn response(
        &mut self,
        id: &Value,
        outcome: Result<Value, wire::RpcError>,
        out: &mut Vec<Output>,
    ) {
        let Turn::Starting { request, .. } = &self.turn else {
            return;
        };
        if id.as_u64() != Some(*request) {
            return;
        }
        match outcome {
            Ok(result) => {
                if let (Turn::Starting { id, .. }, Some(turn)) = (
                    &mut self.turn,
                    result.pointer("/turn/id").and_then(Value::as_str),
                ) {
                    *id = Some(turn.to_owned());
                }
            }
            Err(error) => {
                let Turn::Starting { text, .. } = mem::take(&mut self.turn) else {
                    return;
                };
                out.push(Output::Event(build::untaken_replay(&self.thread, &text)));
                let failure = failures::start_error(&error);
                self.emit_failure(failure, out);
                out.push(Output::Event(build::result(
                    &self.thread,
                    build::Ending {
                        completed: false,
                        error: Some(format!("Codex couldn't start the turn: {}", error.message)),
                        text: None,
                        duration_ms: 0,
                        model: &self.model,
                        window: self.window,
                    },
                )));
                self.interrupt_wanted = false;
                self.after_turn(true, out);
            }
        }
    }

    /// What waited for the turn that ended: dropped when this session
    /// interrupted it, as Claude Code drops it and the daemon holds what
    /// came after; started otherwise.
    fn after_turn(&mut self, interrupted: bool, out: &mut Vec<Output>) {
        self.final_error = None;
        self.billing_limit = false;
        if mem::take(&mut self.interrupting) && interrupted {
            self.waiting.clear();
        } else {
            self.start_waiting(out);
        }
    }

    fn turn_started(&mut self, params: &Value, out: &mut Vec<Output>) {
        let id = text(params.pointer("/turn/id")).to_owned();
        let sent = match mem::take(&mut self.turn) {
            Turn::Starting { text, .. } => Some(text),
            _ => None,
        };
        self.turn = Turn::Running { id };
        self.final_text = None;
        out.push(Output::Event(build::init(
            &self.thread,
            &self.model,
            &self.mcp_servers,
        )));
        if let Some(sent) = sent {
            out.push(Output::Event(self.replay(&sent)));
        }
        if mem::take(&mut self.interrupt_wanted)
            && let Some((_, request)) = self.interrupt()
        {
            out.push(Output::Send(request));
        }
    }

    /// Ends the active turn if `params` names it, appending its outcome to `out`.
    fn turn_completed(&mut self, params: &Value, out: &mut Vec<Output>) {
        let turn = params.get("turn").unwrap_or(&Value::Null);
        let id = turn.get("id").and_then(Value::as_str);
        if id.is_some() && id == self.turn.id() {
            self.finish_turn(text(turn.get("status")), turn, out);
        }
    }

    /// Appends the outcome for `status` and completion details `turn` to `out`, then starts queued work.
    fn finish_turn(&mut self, status: &str, turn: &Value, out: &mut Vec<Output>) {
        self.close_open("The turn ended before this call finished.", out);
        self.file_calls.clear();
        let error = turn
            .get("error")
            .filter(|error| !error.is_null())
            .map(|error| text(error.get("message")).to_owned())
            .or_else(|| self.final_error.as_ref()?.failure.text.clone());
        self.complete_failure(status, turn, out);
        out.push(Output::Event(build::result(
            &self.thread,
            build::Ending {
                completed: status == "completed",
                error: error.filter(|_| status == "failed"),
                text: self.final_text.take(),
                duration_ms: turn.get("durationMs").and_then(Value::as_u64).unwrap_or(0),
                model: &self.model,
                window: self.window,
            },
        )));
        self.previous_turn = mem::take(&mut self.turn).id().map(str::to_owned);
        self.interrupt_wanted = false;
        self.after_turn(status == "interrupted", out);
    }

    /// Appends a failure to `out` when `status` calls for one, combining
    /// any buffered error with the completion details in `turn`.
    fn complete_failure(&mut self, status: &str, turn: &Value, out: &mut Vec<Output>) {
        let completed = turn.get("error").unwrap_or(&Value::Null);
        let failure = match status {
            "failed" => {
                let completion = failures::turn_error(completed);
                let mut failure = match self.final_error.take() {
                    Some(first) => failures::coalesce(first.failure, completion),
                    None => completion,
                };
                if self.billing_limit
                    && matches!(failure.kind, FailureKind::RateLimit | FailureKind::Other)
                {
                    failure.kind = FailureKind::Billing;
                }
                failure
            }
            "interrupted" if !self.interrupting => HarnessFailure {
                kind: FailureKind::Cancelled { by_hook: false },
                ..failures::turn_error(completed)
            },
            _ => return,
        };
        self.emit_failure(failure, out);
    }

    /// Emits the classified failure before any legacy assistant error used by Concierge.
    fn emit_failure(&self, failure: HarnessFailure, out: &mut Vec<Output>) {
        let legacy = match failure.kind {
            FailureKind::NotSignedIn => Some(build::not_signed_in(
                &self.thread,
                &self.model,
                "Codex isn't signed in. Run `codex login`.",
            )),
            kind => limits::legacy_error(kind)
                .map(|kind| build::failed_answer(&self.thread, &self.model, kind)),
        };
        out.push(Output::Event(Event::Failure(failure)));
        out.extend(legacy.map(Output::Event));
    }

    /// Fails every call still open, with `why`.
    fn close_open(&mut self, why: &str, out: &mut Vec<Output>) {
        for open in mem::take(&mut self.open) {
            out.push(Output::Event(build::tool_results(
                &self.thread,
                open.parent.as_deref(),
                vec![build::tool_result(&open.call, why.into(), true)],
            )));
        }
    }
}

impl Turns for Translator {
    fn is_idle(&self) -> bool {
        matches!(self.turn, Turn::Idle)
    }

    fn waiting(&mut self) -> &mut Vec<String> {
        &mut self.waiting
    }

    fn start_turn(&mut self, text: String, out: &mut Vec<Output>) {
        let mut params = json!({
            "threadId": self.thread,
            "input": self.input(&text),
            "approvalPolicy": "untrusted",
            "sandboxPolicy": self.sandbox,
        });
        if let Some(params) = params.as_object_mut() {
            // Each overrides the thread's own from this turn on.
            if !self.model.is_empty() {
                params.insert("model".to_owned(), self.model.clone().into());
            }
            if let Some(effort) = self.effort {
                params.insert("effort".to_owned(), effort.word().into());
            }
        }
        let (request, message) = self.request("turn/start", params);
        self.turn = Turn::Starting {
            request,
            text,
            id: None,
        };
        out.push(Output::Send(message));
    }
}

/// The string at `value`, or empty.
fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}
