//! MSP to [`ensemblr_harness::Event`].
//!
//! Pure state: notifications go in, events come out. The session owns the
//! requests, the `commandId`s and the queue of turns. Every turn ends in
//! exactly one [`Event::Result`].

mod events;
mod failures;
mod items;
mod limits;
mod questions;
#[cfg(test)]
mod tests;
pub(crate) mod tools;
mod work;

use std::collections::{HashMap, HashSet};
use std::mem;
use std::path::PathBuf;

use ensemblr_harness::{
    AssistantMessage, Event, FailureKind, HarnessFailure, PermissionDecision, PermissionRequestId,
    build,
};
use serde_json::{Value, json};

pub(crate) use work::Child;

/// One message the session sent and Muse hasn't echoed back yet.
#[derive(Debug)]
struct Sent {
    /// The `commandId` it went out under.
    command: String,
    /// The user's text, as the daemon wrote it.
    text: String,
}

/// The turn that runs.
#[derive(Debug)]
struct Turn {
    /// Muse's `turnId`.
    id: String,
    /// The `commandId` that started it, if one did.
    command: Option<String>,
}

/// A tool call whose result hasn't come.
#[derive(Debug, Clone)]
struct Open {
    /// The call's id: Muse's `itemId`.
    call: String,
    /// The `Agent` call of the subagent that made it, if one did.
    parent: Option<String>,
}

/// The token counts of the turn's requests so far.
#[derive(Debug, Default, Clone, Copy)]
struct Tokens {
    /// Input tokens, summed.
    input: u64,
    /// Output tokens, summed.
    output: u64,
    /// Input tokens read from the cache, summed.
    cache_read: u64,
    /// Input tokens written to the cache, summed.
    cache_write: u64,
}

/// Muse's protocol state for one session, and what it says as events.
#[derive(Debug)]
pub(crate) struct Translator {
    /// The session's id.
    session: String,
    /// The worktree, which relative tool paths are resolved against.
    working_directory: PathBuf,
    /// The model answers are labelled with.
    model: String,
    /// The messages sent and not yet echoed.
    sent: Vec<Sent>,
    /// The running turn.
    turn: Option<Turn>,
    /// Turns that already have their result.
    ended: HashSet<String>,
    /// The last turn the session holds: where a branch at the next prompt forks.
    previous_turn: Option<String>,
    /// Whether this session asked to interrupt the running turn.
    interrupting: bool,
    /// Tool calls started and not finished, in start order.
    open: Vec<Open>,
    /// Item ids whose start was already translated.
    started: HashSet<String>,
    /// Item ids whose completion was already translated.
    completed: HashSet<String>,
    /// How many tokens the conversation took at the last request.
    used: Option<u64>,
    /// The model's context window, as Muse said.
    window: Option<u64>,
    /// The turn's token counts.
    tokens: Tokens,
    /// The last answer, held for the token count that follows it.
    held: Option<AssistantMessage>,
    /// The turn's last answer text.
    final_text: Option<String>,
    /// Background tasks and subagents.
    work: work::Work,
    /// Questions waiting for the user, by `userInputId`.
    questions: HashMap<String, questions::Pending>,
    /// The last usage windows reported, to name the one a quota error hit.
    windows: Vec<(&'static str, i64)>,
}

impl Translator {
    /// A translator for `session`, running in `working_directory` on `model`
    /// (Muse's bare `modelId`).
    pub(crate) fn new(session: String, working_directory: PathBuf, model: String) -> Self {
        Self {
            session,
            working_directory,
            model,
            sent: Vec::new(),
            turn: None,
            ended: HashSet::new(),
            previous_turn: None,
            interrupting: false,
            open: Vec::new(),
            started: HashSet::new(),
            completed: HashSet::new(),
            used: None,
            window: None,
            tokens: Tokens::default(),
            held: None,
            final_text: None,
            work: work::Work::default(),
            questions: HashMap::new(),
            windows: Vec::new(),
        }
    }

    /// Labels later answers with `model`.
    pub(crate) fn set_model(&mut self, model: String) {
        self.model = model;
    }

    /// Records `turn` as the last turn of a resumed or forked session.
    pub(crate) fn set_previous_turn(&mut self, turn: Option<String>) {
        self.previous_turn = turn;
    }

    /// Records that `text` is about to go out under `command`, by
    /// `turn/start` or `turn/steer`, so its echo replays it.
    pub(crate) fn turn_sent(&mut self, command: String, text: String) {
        self.sent.push(Sent { command, text });
    }

    /// Records that the running turn is about to be interrupted by us, so its
    /// cancelled end is no failure.
    pub(crate) const fn interrupt_sent(&mut self) {
        self.interrupting = true;
    }

    /// Settles manual compaction of `text` with `success` and optional `error`,
    /// replaying the kept command at the previous branch point without ending a model turn.
    pub(crate) fn manual_compacted(
        &mut self,
        text: &str,
        success: bool,
        error: Option<String>,
    ) -> Vec<Event> {
        let mut out = Vec::new();
        self.flush(&mut out);
        out.push(self.kept_replay(text));
        out.push(build::result(&self.session, build::Ending {
            completed: success,
            error,
            text: None,
            duration_ms: 0,
            model: &self.model,
            window: self.window,
        }));
        out
    }

    /// Settles refused queued manual `text` with `error`, without changing model turns.
    pub(crate) fn manual_refused(&mut self, text: &str, error: String) -> Vec<Event> {
        vec![
            build::untaken_replay(&self.session, text),
            build::result(&self.session, build::Ending {
                completed: false,
                error: Some(error),
                text: None,
                duration_ms: 0,
                model: &self.model,
                window: self.window,
            }),
        ]
    }

    /// Forgets the unaccepted steer `command` without ending any turn or emitting a result.
    pub(crate) fn forget_sent(&mut self, command: &str) {
        self.sent.retain(|sent| sent.command != command);
    }

    /// The events of Muse refusing the request `command` with `error`. A
    /// refused `turn/start` ends its turn here; a refused steer says nothing.
    pub(crate) fn turn_rejected(&mut self, command: &str, error: &str) -> Vec<Event> {
        let Some(at) = self.sent.iter().position(|sent| sent.command == command) else {
            return Vec::new();
        };
        let sent = self.sent.remove(at);
        if self.turn.is_some() {
            return vec![build::untaken_replay(&self.session, &sent.text)];
        }
        let mut out = vec![build::untaken_replay(&self.session, &sent.text)];
        self.fail(
            HarnessFailure {
                kind: FailureKind::Other,
                text: Some(error.to_owned()),
                http_status: None,
            },
            &mut out,
        );
        out.push(self.result(
            false,
            Some(format!("Muse couldn't start the turn: {error}")),
            0,
        ));
        out
    }

    /// The running turn's id, which interrupt and steer name.
    pub(crate) fn turn_id(&self) -> Option<&str> {
        self.turn.as_ref().map(|turn| turn.id.as_str())
    }

    /// The events of the notification `method` with `params`. Another
    /// session's are dropped; a method this crate doesn't know arrives as
    /// [`Event::Unknown`].
    pub(crate) fn notification(&mut self, method: &str, params: &Value) -> Vec<Event> {
        let mut out = Vec::new();
        if params
            .get("sessionId")
            .and_then(Value::as_str)
            .is_some_and(|id| id != self.session)
        {
            return out;
        }
        match method {
            "session/tokenUsage" => self.token_usage(params),
            "session/contextUsage" => self.context_usage(params),
            _ => {
                self.flush(&mut out);
                self.dispatch(method, params, &mut out);
            }
        }
        out
    }

    /// The rate limit events of a `usage/read` answer. An empty one, as
    /// before the first turn, says nothing.
    pub(crate) fn usage(&mut self, result: &Value) -> Vec<Event> {
        result
            .get("usage")
            .map(|usage| self.rate_limits(usage))
            .unwrap_or_default()
    }

    /// The events of the process ending with `why`: open calls fail,
    /// background work stops, and a turn still owed gets its one result.
    pub(crate) fn exited(&mut self, why: &str) -> Vec<Event> {
        let mut out = Vec::new();
        self.flush(&mut out);
        let owed = self.turn.is_some() || !self.sent.is_empty();
        for sent in mem::take(&mut self.sent) {
            out.push(build::untaken_replay(&self.session, &sent.text));
        }
        self.close_open(why, &mut out);
        self.stop_work(why, &mut out);
        self.cancel_questions(&mut out);
        if owed {
            self.fail(
                HarnessFailure {
                    kind: FailureKind::Disconnected,
                    text: Some(why.to_owned()),
                    http_status: None,
                },
                &mut out,
            );
            out.push(self.result(false, Some(why.to_owned()), 0));
            self.end_turn();
        }
        out
    }

    /// The request that answers the Question `id` with `decision`, without
    /// its `commandId`, or `None` when `id` is no Question. The Question
    /// stays until [`Self::acknowledge_answer`], so a refused answer can be
    /// corrected.
    pub(crate) fn answer(
        &mut self,
        id: &PermissionRequestId,
        decision: &PermissionDecision,
    ) -> Option<(&'static str, Value)> {
        let pending = self.questions.get_mut(id.as_str())?;
        let (method, mut params) = questions::reply(pending, decision);
        pending.sent(method);
        if let Some(params) = params.as_object_mut() {
            params.insert("sessionId".to_owned(), json!(self.session));
            params.insert("userInputId".to_owned(), json!(id.as_str()));
        }
        Some((method, params))
    }

    /// Forgets the Question `id`: Muse accepted what [`Self::answer`] built.
    pub(crate) fn acknowledge_answer(&mut self, id: &PermissionRequestId) {
        self.questions.remove(id.as_str());
    }

    /// Routes a notification that isn't a token count.
    fn dispatch(&mut self, method: &str, params: &Value, out: &mut Vec<Event>) {
        match method {
            "turn/started" => self.turn_started(params, out),
            "turn/completed" => self.turn_completed(params, out),
            "turn/modelRetryScheduled" => out.push(failures::retry(params)),
            "item/started" | "item/updated" => self.item_changed(params, out),
            "item/completed" => self.item_completed(params, out),
            "item/delta" => self.delta(params, out),
            "userInput/requested" => self.question(params, out),
            "userInput/settled" => self.settled(params, out),
            "usage/changed" => out.extend(self.rate_limits(params)),
            "session/goalChanged" => out.push(work::goal(params)),
            "session/modelChanged" => {
                if let Some(model) = params.get("modelId").and_then(Value::as_str) {
                    model.clone_into(&mut self.model);
                }
            }
            "session/started"
            | "session/closed"
            | "session/statusChanged"
            | "session/branchChanged"
            | "session/approvalModeChanged"
            | "session/reasoningEffortChanged"
            | "turn/foregroundCompleted"
            | "turn/modelAttemptStarted" => {}
            _ => out.push(Event::Unknown(json!({"method": method, "params": params}))),
        }
    }

    /// Starts the turn `params` names.
    fn turn_started(&mut self, params: &Value, out: &mut Vec<Event>) {
        let id = string(params, "turnId").to_owned();
        if self.ended.contains(&id) || self.turn_id() == Some(id.as_str()) {
            return;
        }
        self.turn = Some(Turn {
            id,
            command: params
                .get("commandId")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
        self.final_text = None;
        self.tokens = Tokens::default();
        out.push(events::init(&self.session, &self.model));
    }

    /// Ends the running turn with its one result.
    fn turn_completed(&mut self, params: &Value, out: &mut Vec<Event>) {
        let id = string(params, "turnId");
        if self.turn_id() != Some(id) {
            return;
        }
        let terminal = string(params, "terminal");
        let command = self.turn.as_ref().and_then(|turn| turn.command.clone());
        if let Some(at) = self
            .sent
            .iter()
            .position(|sent| Some(&sent.command) == command.as_ref())
        {
            let sent = self.sent.remove(at);
            out.push(build::untaken_replay(&self.session, &sent.text));
        }
        self.close_open("The turn ended before this call finished.", out);
        self.cancel_questions(out);
        let mut error = None;
        match terminal {
            "completed" => {
                if params.get("finishReason").and_then(Value::as_str) == Some("content_filter") {
                    self.fail(failures::refusal(params), out);
                }
            }
            "cancelled" if self.interrupting => {}
            "cancelled" => self.fail(
                HarnessFailure {
                    kind: FailureKind::Cancelled { by_hook: false },
                    text: params
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    http_status: None,
                },
                out,
            ),
            _ => {
                let failure = failures::turn(params);
                error.clone_from(&failure.text);
                if let Some(limit) = self.quota(params) {
                    out.push(limit);
                }
                self.fail(failure, out);
            }
        }
        let duration = params
            .get("durationMs")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        out.push(self.result(terminal == "completed", error, duration));
        self.end_turn();
    }

    /// Forgets the turn that just got its result.
    fn end_turn(&mut self) {
        self.interrupting = false;
        if let Some(turn) = self.turn.take() {
            self.ended.insert(turn.id.clone());
            self.previous_turn = Some(turn.id);
        }
    }

    /// Fails every call still open, with `why`.
    fn close_open(&mut self, why: &str, out: &mut Vec<Event>) {
        for open in mem::take(&mut self.open) {
            out.push(events::tool_result(
                &self.session,
                open.parent.as_deref(),
                &open.call,
                why.into(),
                true,
                false,
            ));
        }
    }
}

/// The string at `key` of `value`, or empty.
fn string<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}
