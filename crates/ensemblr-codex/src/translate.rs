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
    AssistantMessage, BRANCH_POINT, Event, HarnessFailure, McpServer, PermissionDecision,
    PermissionRequestId, RequestIds, SUBAGENT_CALL, SessionError, Turns, factory_command,
    try_collect,
};
use serde_json::{Value, json};
use tokio::time::Instant;

pub(crate) use ensemblr_harness::Output;

use crate::gate;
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
    /// Whether this session asked to interrupt the turn that runs, so its
    /// interrupted end is no failure.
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
    /// The same call, by the turn the Subagent is on.
    child_turns: HashMap<String, String>,
    /// The last thing each Subagent's thread said.
    child_text: HashMap<String, String>,
    asks: asks::Asks,
}

/// How long Codex has to deliver completion and its additional details after a final error.
const FINAL_ERROR_GRACE: Duration = Duration::from_secs(2);

/// How long Codex has to announce a turn after `turn/start`.
/// Match the thread-opening budget so slow app-server setup has time to
/// finish. This bounds confirmation only, so model execution can take longer.
const TURN_START_TIMEOUT: Duration = Duration::from_secs(120);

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
        deadline: Instant,
    },
    /// The turn `id` runs.
    Running { id: String },
}

impl Turn {
    /// The active turn's id, once Codex has named it and until its result is published.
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
            child_turns: HashMap::new(),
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

    /// The Factory command `text` opens with whose staged skill Codex didn't
    /// list, so it would go out as plain text.
    pub(crate) fn unavailable_command<'a>(&self, text: &'a str) -> Option<&'a str> {
        factory_command(text).filter(|command| {
            !self
                .skills
                .iter()
                .any(|skill| skill.staged && skill.name == *command)
        })
    }

    /// What a turn or a Steer sends for `text`: the text, then each listed
    /// skill a line of it names as `/<name>`, as Codex's own TUI sends a
    /// `$<name>` mention. Codex loads a `skill` input's `SKILL.md` into the
    /// turn; the text goes as written. Ordinary skills retain line matching,
    /// while bundled Factory commands require the initiating token.
    fn input(&self, text: &str) -> Value {
        let named = text
            .trim_start()
            .lines()
            .enumerate()
            .filter_map(|(index, line)| {
                let name = line
                    .trim_start()
                    .strip_prefix('/')?
                    .split_whitespace()
                    .next()?;
                if index != 0 && name.starts_with("factory:") {
                    return None;
                }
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

    /// The `turn/steer` that adds `text` to a running turn, or `None` when the
    /// prompt should go through the normal send path.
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

    /// Returns the replay of `text`, naming the thread's last turn before it
    /// as where a branch at it forks. It is also what Codex taking a Steer of
    /// `text` into the running turn emits, as Claude Code replays a message
    /// sent mid-turn.
    pub(crate) fn replay(&self, text: &str) -> Event {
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

    /// An id for a request built later, which no other request gets.
    pub(crate) const fn request_id(&mut self) -> u64 {
        self.ids.issue()
    }

    /// A request for Codex under a fresh id.
    pub(crate) fn request(&mut self, method: &str, params: Value) -> (u64, Value) {
        let id = self.request_id();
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
    /// Messages waiting for that turn are dropped, however it ends; those
    /// sent afterwards wait as usual.
    pub(crate) fn interrupt(&mut self) -> Option<(u64, Value)> {
        if matches!(self.turn, Turn::Idle) {
            return None;
        }
        self.waiting.clear();
        self.interrupting = true;
        let Some(turn) = self.turn.id().map(str::to_owned) else {
            self.interrupt_wanted = true;
            return None;
        };
        Some(self.interrupt_request(&turn))
    }

    /// The `turn/interrupt` request for `turn`, with the id of its reply.
    fn interrupt_request(&mut self, turn: &str) -> (u64, Value) {
        let params = json!({"threadId": self.thread, "turnId": turn});
        self.request("turn/interrupt", params)
    }

    /// Appends to `out` the interrupt asked for before Codex named the turn
    /// `turn`, once.
    fn flush_interrupt(&mut self, turn: &str, out: &mut Vec<Output>) {
        if mem::take(&mut self.interrupt_wanted) {
            let (_, request) = self.interrupt_request(turn);
            out.push(Output::Send(request));
        }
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

    /// Follows the turns of the Subagents, as `method` with `params` tells of
    /// one. Each has a turn id of its own.
    fn follow_child_turn(&mut self, method: &str, params: &Value) {
        let turn = params.get("turnId").or_else(|| params.pointer("/turn/id"));
        let (Some(turn), Some(Some(call))) = (turn.and_then(Value::as_str), self.parent_of(params))
        else {
            return;
        };
        if method == "turn/completed" {
            self.child_turns.remove(turn);
        } else if !self.child_turns.contains_key(turn) {
            self.child_turns.insert(turn.to_owned(), call);
        }
    }

    /// `event`, a hook's, naming the Subagent whose call it asks about. A hook
    /// says which turn its call belongs to and nothing else of who makes it.
    pub(crate) fn naming_subagent(&self, event: Event) -> Event {
        let Event::ToolGate(mut request) = event else {
            return event;
        };
        let turn = request.extra.remove(gate::TURN);
        let call = turn.and_then(|turn| self.child_turns.get(turn.as_str()?).cloned());
        request
            .extra
            .extend(call.map(|call| (SUBAGENT_CALL.to_owned(), call.into())));
        Event::ToolGate(request)
    }

    /// Translates a server notification and appends its events to `out`.
    fn notification(&mut self, method: &str, params: &Value, out: &mut Vec<Output>) {
        self.follow_child_turn(method, params);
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
                    self.flush_interrupt(turn, out);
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
                self.after_turn(out);
            }
        }
    }

    /// Starts what waited for the turn that ended. An interrupt from this
    /// session already dropped what waited before it.
    fn after_turn(&mut self, out: &mut Vec<Output>) {
        self.final_error = None;
        self.billing_limit = false;
        self.interrupting = false;
        self.start_waiting(out);
    }

    /// Appends the start of the turn named in `params` to `out`, with the
    /// replay of what started it and an interrupt asked for before it had an
    /// id.
    fn turn_started(&mut self, params: &Value, out: &mut Vec<Output>) {
        let id = text(params.pointer("/turn/id")).to_owned();
        let sent = match mem::take(&mut self.turn) {
            Turn::Starting { text, .. } => Some(text),
            _ => None,
        };
        self.turn = Turn::Running { id: id.clone() };
        self.final_text = None;
        out.push(Output::Event(build::init(
            &self.thread,
            &self.model,
            &self.mcp_servers,
        )));
        if let Some(sent) = sent {
            out.push(Output::Event(self.replay(&sent)));
        }
        self.flush_interrupt(&id, out);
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

    /// Enqueues the turn for `text` in `out` with the current model,
    /// thinking level and approval and sandbox settings.
    fn start_turn(&mut self, text: String, out: &mut Vec<Output>) {
        let mut params = json!({
            "threadId": self.thread,
            "input": self.input(&text),
            "approvalPolicy": "untrusted",
            "approvalsReviewer": crate::config::USER_REVIEWER,
            "sandboxPolicy": self.sandbox,
        });
        if let Some(params) = params.as_object_mut() {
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
            deadline: Instant::now() + TURN_START_TIMEOUT,
        };
        out.push(Output::Send(message));
    }
}

/// The string at `value`, or empty.
fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or_default()
}
