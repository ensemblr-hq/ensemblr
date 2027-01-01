//! Native goal controls and reconciliation of Codex's background terminal list.

mod output;

use std::collections::{HashMap, HashSet};
use std::future::pending;
use std::time::Duration;

use ensemblr_harness::{
    Background, BackgroundEnded, BackgroundKind, BackgroundOutcome, BackgroundOutput,
    BackgroundStarted, BackgroundStatus, BackgroundTask, Event, GoalCapability, GoalChange, Outbox,
    SessionCapabilities, SessionError,
};
use serde_json::{Value, json};
use tokio::time::Instant;

use super::{CallError, CodexSession, REQUEST_TIMEOUT};
use crate::gate::Relay;
use crate::wire::{Incoming, METHOD_NOT_FOUND, RpcError};
use output::Tails;

pub(super) const GOAL_GET: &str = "thread/goal/get";
pub(super) const GOAL_SET: &str = "thread/goal/set";
pub(super) const GOAL_CLEAR: &str = "thread/goal/clear";
const LIST: &str = "thread/backgroundTerminals/list";
const TERMINATE: &str = "thread/backgroundTerminals/terminate";
const REFRESH: Duration = Duration::from_secs(5);
const EXIT_GRACE: Duration = Duration::from_secs(1);

/// One full list traversal, reconciled only when the last page arrives.
#[derive(Debug, Default)]
struct Listing {
    id: u64,
    terminals: Vec<Terminal>,
    cursors: HashSet<String>,
    ended: HashSet<String>,
}

/// The list joins process IDs used for stop to item IDs used for output and exit.
#[derive(Debug)]
struct Terminal {
    process: String,
    item: String,
    command: String,
    discarded_bytes: u64,
}

impl Terminal {
    /// Reads a terminal from one list row, or returns `None` for malformed data.
    fn read(value: &Value) -> Option<Self> {
        Some(Self {
            process: value.get("processId")?.as_str()?.to_owned(),
            item: value.get("itemId")?.as_str()?.to_owned(),
            command: value.get("command")?.as_str()?.to_owned(),
            discarded_bytes: 0,
        })
    }

    /// Builds the public task row with this Session's detection of stop support.
    fn task(&self, can_stop: bool) -> BackgroundTask {
        BackgroundTask {
            id: self.process.clone(),
            run_id: Some(self.process.clone()),
            call: None,
            kind: BackgroundKind::Shell,
            description: self.command.clone(),
            command: Some(self.command.clone()),
            started_at: None,
            status: BackgroundStatus::Running,
            usage: None,
            last_tool: None,
            summary: None,
            can_stop,
            has_output: true,
        }
    }

    /// Creates the lifecycle event for a newly discovered terminal.
    fn started(&self) -> Event {
        Event::Background(Background::Started(BackgroundStarted {
            id: self.process.clone(),
            run_id: Some(self.process.clone()),
            call: None,
            kind: "shell".to_owned(),
            is_backgrounded: Some(true),
            description: self.command.clone(),
            extra: serde_json::Map::new(),
        }))
    }

    /// What the terminal printed so far, from its tail in `tails`, counting
    /// the bytes the memory cap dropped.
    fn printed(&self, tails: &Tails) -> BackgroundOutput {
        let output = tails.of_item(&self.item).unwrap_or_default();
        BackgroundOutput {
            total_bytes: output.total_bytes.saturating_add(self.discarded_bytes),
            truncated: output.truncated || self.discarded_bytes > 0,
            ..output
        }
    }

    /// Creates the lifecycle event for a terminal's observed `outcome` with
    /// its last `output`, and the exit code and the run time of the command
    /// `item` Codex completed, when it reported one. Codex says nothing else
    /// about an end.
    fn ended(
        &self,
        outcome: BackgroundOutcome,
        item: Option<&Value>,
        output: Option<BackgroundOutput>,
    ) -> Event {
        let number = |key| item.and_then(|item| item.get(key)).and_then(Value::as_i64);
        Event::Background(Background::Ended(BackgroundEnded {
            id: self.process.clone(),
            run_id: Some(self.process.clone()),
            call: None,
            outcome,
            summary: String::new(),
            exit_code: number("exitCode").and_then(|code| i32::try_from(code).ok()),
            duration_ms: number("durationMs").and_then(|ms| u64::try_from(ms).ok()),
            output,
            extra: serde_json::Map::new(),
        }))
    }
}

/// What the finished command `item` printed: the output Codex sends with it,
/// unless more than that `streamed` and some of it is left. Less streams when a
/// terminal printed before the Session was resumed, or past the memory cap.
fn last_output(streamed: Option<BackgroundOutput>, item: &Value) -> Option<BackgroundOutput> {
    let whole = item.get("aggregatedOutput").and_then(Value::as_str);
    match (streamed, whole.filter(|text| !text.is_empty())) {
        (Some(streamed), Some(whole))
            if !streamed.text.is_empty() && streamed.total_bytes > whole.len() as u64 =>
        {
            Some(streamed)
        }
        (_, Some(whole)) => Some(BackgroundOutput {
            text: whole.to_owned(),
            total_bytes: whole.len() as u64,
            truncated: false,
        }),
        (streamed, None) => streamed,
    }
}

/// Per-Session activity kept across cancellation of `next_event` by the daemon.
#[derive(Debug)]
pub(super) struct Activity {
    pub capabilities: SessionCapabilities,
    terminals: HashMap<String, Terminal>,
    missing: HashMap<String, (Terminal, Instant)>,
    tails: Tails,
    listing: Option<Listing>,
    deadline: Option<Instant>,
    refresh_again: bool,
}

impl Activity {
    /// Starts with Codex's native capabilities, to be downgraded on unsupported calls.
    pub(super) fn new() -> Self {
        Self {
            capabilities: SessionCapabilities {
                goal_budget: true,
                goal: GoalCapability::Native,
                stop_background: true,
                move_to_background: false,
                read_output: true,
                interrupt_spares_background: true,
            },
            terminals: HashMap::new(),
            missing: HashMap::new(),
            tails: Tails::default(),
            listing: None,
            deadline: None,
            refresh_again: false,
        }
    }

    /// Gives the earliest pending refresh, page timeout, missing exit, or final tail expiration.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.deadline
            .into_iter()
            .chain(self.tails.deadline())
            .chain(self.missing.values().map(|(_, deadline)| *deadline))
            .min()
    }

    /// Schedules a refresh, allowing a traversal already underway to finish.
    fn refresh(&mut self) {
        if !self.capabilities.read_output {
            return;
        }
        if self.listing.is_some() {
            self.refresh_again = true;
        } else {
            self.deadline = Some(Instant::now());
        }
    }

    /// Schedules the next poll after a complete or failed traversal.
    fn after_list(&mut self) {
        let refresh_again = std::mem::take(&mut self.refresh_again);
        self.deadline = if !self.capabilities.read_output {
            None
        } else if refresh_again {
            Some(Instant::now())
        } else if !self.terminals.is_empty() {
            Some(Instant::now() + REFRESH)
        } else {
            None
        };
    }

    /// Downgrades the capability for `method` on JSON-RPC method-not-found and returns the public result.
    pub(super) fn decode_reply(
        &mut self,
        method: &str,
        result: Result<Value, CallError>,
    ) -> Result<Value, SessionError> {
        if let Err(CallError::Rpc(RpcError {
            code: Some(METHOD_NOT_FOUND),
            ..
        })) = &result
        {
            match method {
                GOAL_GET | GOAL_SET | GOAL_CLEAR => self.capabilities.goal = GoalCapability::None,
                LIST => {
                    self.capabilities.read_output = false;
                    self.capabilities.stop_background = false;
                    self.tails = Tails::default();
                }
                TERMINATE => self.capabilities.stop_background = false,
                "turn/interrupt" => self.capabilities.interrupt_spares_background = false,
                _ => {}
            }
        }
        if method == GOAL_GET
            && matches!(&result, Err(CallError::Rpc(error)) if error.message == "goals feature is disabled")
        {
            self.capabilities.goal = GoalCapability::None;
        }
        result.map_err(SessionError::from)
    }

    /// Returns the tail for terminal `id`, including a bounded final tail after it ends.
    pub(super) fn output(&self, id: &str) -> Result<BackgroundOutput, SessionError> {
        if !self.capabilities.read_output {
            return Err(SessionError::Refused(
                "Codex cannot read background output".to_owned(),
            ));
        }
        let terminal = self.terminals.get(id).or_else(|| {
            self.missing
                .values()
                .find_map(|(terminal, _)| (terminal.process == id).then_some(terminal))
        });
        terminal
            .map(|terminal| terminal.printed(&self.tails))
            .or_else(|| self.tails.output(id))
            .ok_or_else(|| SessionError::Refused("Codex has no terminal with that id".to_owned()))
    }

    /// Stores `delta` for command `id`, counting bytes lost to the memory cap on listed terminals.
    fn append_output(&mut self, id: &str, delta: &str) {
        let terminal = self
            .terminals
            .values_mut()
            .find(|terminal| terminal.item == id)
            .or_else(|| self.missing.get_mut(id).map(|(terminal, _)| terminal));
        let process = terminal.as_ref().map(|terminal| terminal.process.as_str());
        if !self.tails.append(id, process, delta)
            && let Some(terminal) = terminal
        {
            terminal.discarded_bytes = terminal.discarded_bytes.saturating_add(delta.len() as u64);
        }
    }

    /// Folds command completion into the live registry, preserving outcomes ahead of list reconciliation.
    fn command_ended(&mut self, params: &Value) -> Option<Event> {
        let item = params.get("item")?;
        if item.get("type")?.as_str()? != "commandExecution" {
            return None;
        }
        let id = item.get("id")?.as_str()?;
        let outcome = match item.get("status")?.as_str()? {
            "inProgress" => return None,
            "completed"
                if item
                    .get("exitCode")
                    .and_then(Value::as_i64)
                    .is_some_and(|code| code != 0) =>
            {
                BackgroundOutcome::Failed
            }
            "completed" => BackgroundOutcome::Completed,
            "failed" => BackgroundOutcome::Failed,
            "declined" => BackgroundOutcome::Stopped,
            other => BackgroundOutcome::Other(other.to_owned()),
        };
        if let Some(listing) = self.listing.as_mut() {
            listing.ended.insert(id.to_owned());
        }
        self.tails.finish(id);
        let process = self
            .terminals
            .values()
            .find(|terminal| terminal.item == id)
            .map(|terminal| terminal.process.clone());
        let terminal = process
            .and_then(|process| self.terminals.remove(&process))
            .or_else(|| self.missing.remove(id).map(|(terminal, _)| terminal))?;
        let streamed = self
            .capabilities
            .read_output
            .then(|| terminal.printed(&self.tails));
        let output = last_output(streamed, item);
        Some(terminal.ended(outcome, Some(item), output))
    }

    /// Ends terminals whose completed notification did not follow the list reply in time.
    fn expire_missing(&mut self, now: Instant, events: &mut std::collections::VecDeque<Event>) {
        self.missing.retain(|_, (terminal, deadline)| {
            if *deadline > now {
                return true;
            }
            self.tails.finish(&terminal.item);
            let output = self
                .capabilities
                .read_output
                .then(|| terminal.printed(&self.tails));
            let outcome = BackgroundOutcome::Other("ended".to_owned());
            events.push_back(terminal.ended(outcome, None, output));
            false
        });
    }

    /// Replaces the live list with a full traversal and returns the lifecycle events and snapshot.
    fn reconcile(&mut self, listing: Listing) -> Vec<Event> {
        let mut events = Vec::new();
        let mut next = HashMap::new();
        let mut tasks = Vec::new();
        for mut terminal in listing.terminals {
            if listing.ended.contains(&terminal.item) || next.contains_key(&terminal.process) {
                continue;
            }
            let old = self.terminals.remove(&terminal.process).or_else(|| {
                self.missing
                    .remove(&terminal.item)
                    .map(|(terminal, _)| terminal)
            });
            if let Some(old) = old {
                terminal.discarded_bytes = old.discarded_bytes;
            } else {
                events.push(terminal.started());
            }
            self.tails.identify(&terminal.item, &terminal.process);
            tasks.push(terminal.task(self.capabilities.stop_background));
            next.insert(terminal.process.clone(), terminal);
        }
        let expires = Instant::now() + EXIT_GRACE;
        for terminal in self.terminals.drain().map(|(_, terminal)| terminal) {
            self.missing
                .insert(terminal.item.clone(), (terminal, expires));
        }
        self.terminals = next;
        self.after_list();
        events.push(Event::Background(Background::Snapshot(tasks)));
        events
    }
}

impl CodexSession {
    /// Reads the attached thread's goal and requests its terminals when reopening it.
    pub(super) async fn open_activity(&mut self, reopens: bool) {
        let params = json!({"threadId": self.session_id.to_string()});
        if let Err(error) = self.activity_call(GOAL_GET, params).await {
            tracing::debug!(%error, "couldn't read Codex's goal");
        }
        if reopens {
            self.send_list_page(Listing::default(), None);
        }
    }

    /// Applies a user-origin goal `change`; Codex reports its effects through notifications.
    pub(super) async fn mutate_goal(&mut self, change: GoalChange) -> Result<(), SessionError> {
        if self.activity.capabilities.goal == GoalCapability::None {
            return Err(SessionError::Refused(
                "Codex does not support native goal controls".to_owned(),
            ));
        }
        let thread = self.session_id.to_string();
        let (method, params) = match change {
            GoalChange::Set {
                objective,
                token_budget,
            } => (
                GOAL_SET,
                json!({
                    "threadId": thread, "origin": "user", "objective": objective, "tokenBudget": token_budget
                }),
            ),
            GoalChange::Clear => (GOAL_CLEAR, json!({"threadId": thread, "origin": "user"})),
            change => {
                let status = if change == GoalChange::Pause {
                    "paused"
                } else {
                    "active"
                };
                (
                    GOAL_SET,
                    json!({"threadId": thread, "origin": "user", "status": status}),
                )
            }
        };
        self.activity_call(method, params).await.map(drop)
    }

    /// Stops the terminal named by `id`, accepting an exit that raced the stop.
    pub(super) async fn stop_terminal(&mut self, id: &str) -> Result<(), SessionError> {
        if !self.activity.terminals.contains_key(id) {
            if self.activity.tails.knows(id)
                || self
                    .activity
                    .missing
                    .values()
                    .any(|(terminal, _)| terminal.process == id)
            {
                return Ok(());
            }
            return Err(SessionError::Refused(
                "Codex can stop individual background terminals only".to_owned(),
            ));
        }
        if !self.activity.capabilities.stop_background {
            return Err(SessionError::Refused(
                "Codex cannot stop background terminals".to_owned(),
            ));
        }
        let params = json!({"threadId": self.session_id.to_string(), "processId": id});
        self.activity.refresh();
        self.activity_call(TERMINATE, params).await.map(drop)
    }

    /// Calls `method` with `params`, checking for an unsupported RPC.
    async fn activity_call(&mut self, method: &str, params: Value) -> Result<Value, SessionError> {
        let (id, message) = self.translator.request(method, params);
        let result = self.send_rpc(id, &message, REQUEST_TIMEOUT)?.await;
        self.activity.decode_reply(method, result)
    }

    /// Runs the scheduled terminal refresh or expires its unanswered page.
    pub(super) fn refresh_due(&mut self) {
        let now = Instant::now();
        self.activity.tails.expire(now);
        self.activity.expire_missing(now, &mut self.ready);
        if self.activity.deadline.is_none_or(|deadline| deadline > now) {
            return;
        }
        if self.activity.listing.take().is_some() {
            tracing::debug!("Codex did not answer a background terminal list page");
            self.activity.after_list();
        } else {
            self.send_list_page(Listing::default(), None);
        }
    }

    /// Observes lifecycle notifications and consumes list replies belonging to the activity driver.
    pub(super) fn observe_activity(&mut self, incoming: &Incoming) -> bool {
        match incoming {
            Incoming::Notification { method, params } if self.translator.is_main(params) => {
                match method.as_str() {
                    "turn/completed" => self.activity.refresh(),
                    "item/completed" => self.ready.extend(self.activity.command_ended(params)),
                    "item/commandExecution/outputDelta"
                        if self.activity.capabilities.read_output =>
                    {
                        if let (Some(id), Some(delta)) = (
                            params.get("itemId").and_then(Value::as_str),
                            params.get("delta").and_then(Value::as_str),
                        ) {
                            self.activity.append_output(id, delta);
                        }
                        return true;
                    }
                    _ => {}
                }
            }
            Incoming::Response { id, outcome }
                if self
                    .activity
                    .listing
                    .as_ref()
                    .is_some_and(|page| id.as_u64() == Some(page.id)) =>
            {
                if let Some(listing) = self.activity.listing.take() {
                    self.read_page(listing, outcome.clone());
                }
                return true;
            }
            _ => {}
        }
        false
    }

    /// Sends the next list request for `cursor`, persisting its state before waiting for stdout.
    fn send_list_page(&mut self, mut listing: Listing, cursor: Option<&str>) {
        let (id, message) = self.translator.request(
            LIST,
            json!({"threadId": self.session_id.to_string(), "cursor": cursor}),
        );
        match self.send_value(&message) {
            Ok(()) => {
                listing.id = id;
                self.activity.listing = Some(listing);
                self.activity.deadline = Some(Instant::now() + REQUEST_TIMEOUT);
            }
            Err(error) => {
                tracing::debug!(%error, "couldn't request Codex's background terminals");
                self.activity.after_list();
            }
        }
    }

    /// Applies one page reply; an invalid or partial traversal leaves the last full list intact.
    fn read_page(&mut self, mut listing: Listing, outcome: Result<Value, RpcError>) {
        let answer = self
            .activity
            .decode_reply(LIST, outcome.map_err(CallError::Rpc));
        if !self.activity.capabilities.read_output {
            let tasks = self
                .activity
                .terminals
                .values()
                .map(|terminal| BackgroundTask {
                    has_output: false,
                    ..terminal.task(false)
                })
                .collect();
            self.ready
                .push_back(Event::Background(Background::Snapshot(tasks)));
            self.activity.after_list();
            return;
        }
        match answer.and_then(|answer| read_list_page(&answer)) {
            Ok((terminals, cursor)) => {
                listing.terminals.extend(terminals);
                if let Some(cursor) = cursor {
                    if listing.cursors.insert(cursor.clone()) {
                        self.send_list_page(listing, Some(&cursor));
                        return;
                    }
                    tracing::debug!("Codex repeated a background terminal list cursor");
                } else {
                    self.ready.extend(self.activity.reconcile(listing));
                    return;
                }
            }
            Err(error) => tracing::debug!(%error, "couldn't read Codex's background terminals"),
        }
        self.activity.after_list();
    }
}

/// Parses a complete list page and its continuation cursor or refuses malformed data.
fn read_list_page(answer: &Value) -> Result<(Vec<Terminal>, Option<String>), SessionError> {
    let terminals = answer
        .get("data")
        .and_then(Value::as_array)
        .and_then(|data| data.iter().map(Terminal::read).collect());
    let cursor = match answer.get("nextCursor") {
        None | Some(Value::Null) => Some(None),
        Some(Value::String(cursor)) => Some(Some(cursor.clone())),
        _ => None,
    };
    terminals.zip(cursor).ok_or_else(|| {
        SessionError::Refused("Codex returned an invalid background terminal list".to_owned())
    })
}

/// Waits for a gate event, or remains pending when no gate is installed.
pub(super) async fn gate_event(gate: &mut Option<Relay>) -> Event {
    match gate {
        Some(gate) => gate.next_event().await,
        None => pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_never_shows_what_an_earlier_one_printed_under_its_process_id() {
        let mut tails = Tails::default();
        assert!(tails.append("old", Some("p1"), "old output"));
        tails.finish("old");
        let terminal = Terminal {
            process: "p1".to_owned(),
            item: "new".to_owned(),
            command: "true".to_owned(),
            discarded_bytes: 0,
        };
        assert_eq!(terminal.printed(&tails), BackgroundOutput::default());
    }

    #[test]
    fn a_finished_command_keeps_the_fuller_of_its_tail_and_the_output_sent_with_it() {
        let tail = |text: &str| BackgroundOutput {
            text: text.to_owned(),
            total_bytes: text.len() as u64,
            truncated: false,
        };
        let dropped = BackgroundOutput {
            total_bytes: 512,
            truncated: true,
            ..tail("")
        };
        let longer = BackgroundOutput {
            total_bytes: 512,
            truncated: true,
            ..tail("80\n")
        };
        let whole = json!({"aggregatedOutput": "listen on 80\n"});
        let silent = json!({"aggregatedOutput": null});

        for (streamed, item, kept) in [
            (Some(tail("")), &whole, Some(tail("listen on 80\n"))),
            (None, &whole, Some(tail("listen on 80\n"))),
            (Some(tail("80\n")), &whole, Some(tail("listen on 80\n"))),
            (Some(dropped), &whole, Some(tail("listen on 80\n"))),
            (Some(longer.clone()), &whole, Some(longer)),
            (Some(tail("")), &silent, Some(tail(""))),
            (None, &silent, None),
        ] {
            assert_eq!(last_output(streamed, item), kept);
        }
    }
}
