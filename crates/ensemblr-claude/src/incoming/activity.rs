//! Wire payloads for Claude Code's background work and goal.

use std::collections::{HashMap, HashSet};

use ensemblr_harness::{
    Background, BackgroundEnded, BackgroundKind, BackgroundStatus, BackgroundTask, Event, Goal,
    GoalStatus, TaskUsage, background_kind,
};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{Incoming, background, typed_event};

/// What the stream has said about each task so far.
#[derive(Debug, Default)]
pub(crate) struct Runs {
    /// Latest observed run id per task. Claude can reuse a task id on resume.
    latest: HashMap<String, String>,
    /// The tasks that are a command or a Monitor.
    commands: HashSet<String>,
}

impl Runs {
    /// Returns the latest run reported for task `id`, if one was reported.
    pub(crate) fn get(&self, id: &str) -> Option<&str> {
        self.latest.get(id).map(String::as_str)
    }

    /// Records the run ids and kinds in a frame and rejects any frame from an older run.
    /// A snapshot with a stale entry is discarded as a whole to keep membership intact.
    pub(super) fn observe(&mut self, object: &Map<String, Value>) -> bool {
        if object.get("type").and_then(Value::as_str) != Some("system") {
            return true;
        }
        let entries = match object.get("subtype").and_then(Value::as_str) {
            Some("background_tasks_changed") => {
                let Some(tasks) = object.get("tasks").and_then(Value::as_array) else {
                    return true;
                };
                tasks
                    .iter()
                    .filter_map(Value::as_object)
                    .collect::<Vec<_>>()
            }
            Some("task_started" | "task_progress" | "task_updated" | "task_notification") => {
                if object.get("ambient").and_then(Value::as_bool) == Some(true) {
                    return false;
                }
                vec![object]
            }
            _ => return true,
        };
        let known_runs = entries.iter().filter_map(|entry| {
            Some((
                entry.get("task_id")?.as_str()?,
                entry.get("run_id")?.as_str()?,
            ))
        });
        if known_runs
            .clone()
            .any(|(id, run)| self.latest.get(id).is_some_and(|last| run < last.as_str()))
        {
            return false;
        }
        self.latest
            .extend(known_runs.map(|(id, run)| (id.to_owned(), run.to_owned())));
        for entry in &entries {
            let field = |key| entry.get(key).and_then(Value::as_str);
            if let (Some(id), Some(kind)) = (field("task_id"), field("task_type")) {
                if is_command(&background_kind(kind)) {
                    self.commands.insert(id.to_owned());
                } else {
                    self.commands.remove(id);
                }
            }
        }
        true
    }

    /// Reduces the sentence of the end in `incoming` ([`reduce_end`]) when its
    /// task is known to be a command or a Monitor. Any other task's summary is
    /// its own words, a Subagent's answer for one, and stays as it came.
    pub(super) fn reduce(&self, incoming: &mut Incoming) {
        if let Incoming::Event(event) = incoming
            && let Event::Background(Background::Ended(end)) = &mut **event
            && self.commands.contains(&end.id)
        {
            reduce_end(end);
        }
    }
}

/// Whether a task of `kind` runs a command, whose output can be read and whose
/// end Claude Code words itself.
const fn is_command(kind: &BackgroundKind) -> bool {
    matches!(kind, BackgroundKind::Shell | BackgroundKind::Monitor)
}

#[derive(Deserialize)]
struct Progress {
    task_id: String,
    run_id: Option<String>,
    usage: Option<Usage>,
    last_tool_name: Option<String>,
    summary: Option<String>,
}

#[derive(Deserialize)]
struct Usage {
    total_tokens: u64,
    tool_uses: u64,
    duration_ms: u64,
}

#[derive(Deserialize)]
struct Update {
    task_id: String,
    run_id: Option<String>,
    patch: Patch,
}

#[derive(Deserialize)]
struct Patch {
    status: Option<String>,
    is_backgrounded: Option<bool>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Snapshot {
    tasks: Vec<SnapshotEntry>,
}

#[derive(Deserialize)]
struct SnapshotEntry {
    task_id: String,
    run_id: Option<String>,
    task_type: String,
    tool_use_id: Option<String>,
    description: String,
    #[serde(default)]
    ambient: bool,
}

/// Maps a live wire task to its row.
fn task(wire: SnapshotEntry) -> BackgroundTask {
    let kind = background_kind(&wire.task_type);
    BackgroundTask {
        id: wire.task_id,
        run_id: wire.run_id,
        call: wire.tool_use_id,
        has_output: is_command(&kind),
        kind,
        description: wire.description,
        command: None,
        started_at: None,
        status: BackgroundStatus::Running,
        usage: None,
        last_tool: None,
        summary: None,
        can_stop: true,
    }
}

/// Translates a progress frame into a task update, retaining its usage and summary.
pub(super) fn progress(object: Map<String, Value>) -> Incoming {
    background(object, |wire: Progress| Background::Progress {
        id: wire.task_id,
        run_id: wire.run_id,
        usage: wire.usage.map(|usage| TaskUsage {
            tokens: usage.total_tokens,
            tool_uses: usage.tool_uses,
            duration_ms: usage.duration_ms,
        }),
        last_tool: wire.last_tool_name,
        summary: wire.summary,
    })
}

/// Translates a live status or background membership patch. The SDK's
/// separate notification carries terminal outcomes.
pub(super) fn updated(object: Map<String, Value>) -> Incoming {
    let wire = Update::deserialize(&Value::Object(object.clone()));
    if let Ok(wire) = wire {
        let status = match wire.patch.status.as_deref() {
            Some("pending" | "running") => Some(BackgroundStatus::Running),
            Some("paused") => Some(BackgroundStatus::Paused),
            _ => None,
        };
        if status.is_some() || wire.patch.is_backgrounded.is_some() || wire.run_id.is_some() {
            return Incoming::event(Event::Background(Background::Updated {
                id: wire.task_id,
                run_id: wire.run_id,
                status,
                is_backgrounded: wire.patch.is_backgrounded,
                error: wire.patch.error,
            }));
        }
    }
    typed_event(object, Event::System, None)
}

/// Translates a complete snapshot, excluding the SDK's housekeeping tasks.
pub(super) fn snapshot(object: Map<String, Value>) -> Incoming {
    background(object, |wire: Snapshot| {
        Background::Snapshot(
            wire.tasks
                .into_iter()
                .filter(|task| !task.ambient)
                .map(task)
                .collect(),
        )
    })
}

/// How Claude Code opens the sentence that says a command or a Monitor ended,
/// up to the task's quoted name.
const END_OPENINGS: [&str; 2] = ["Background command \"", "Monitor \""];

/// What follows the quoted name in those sentences. The name may hold quotes
/// of its own, so its end is the last one that one of these comes after.
const END_VERBS: [&str; 6] = [
    "completed",
    "failed",
    "was stopped",
    "stream ended",
    "script failed",
    "ended",
];

/// The forms of an exit code in those sentences: what comes before the
/// number and after it.
const EXIT_CODES: [(&str, &str); 3] = [
    (" (exit code ", ")"),
    (" with exit code ", ""),
    (" (exit ", ")"),
];

/// Reduces the sentence of `end` to what it adds to the outcome and the
/// task's name: its exit code goes in a field of its own, and the words that
/// only repeat the outcome go. A summary in any other form stays as it came.
fn reduce_end(end: &mut BackgroundEnded) {
    let Some(said) = after_name(&end.summary) else {
        return;
    };
    let (said, exit_code) = without_exit_code(said);
    end.summary = match said.trim() {
        "completed" | "failed" | "was stopped" => String::new(),
        adds => adds.to_owned(),
    };
    end.exit_code = exit_code;
}

/// What the end sentence `summary` says after the task's quoted name, or
/// `None` when it is no such sentence.
fn after_name(summary: &str) -> Option<&str> {
    let named = END_OPENINGS
        .iter()
        .find_map(|opening| summary.trim().strip_prefix(opening))?;
    named.rmatch_indices("\" ").find_map(|(at, quote)| {
        let said = named.get(at + quote.len()..)?;
        END_VERBS
            .iter()
            .any(|verb| said.starts_with(verb))
            .then_some(said)
    })
}

/// `said` without its exit code, and the code, when it names one.
fn without_exit_code(said: &str) -> (String, Option<i32>) {
    EXIT_CODES
        .iter()
        .find_map(|(before, after)| {
            let (head, rest) = said.split_once(before)?;
            let digits = rest
                .find(|ch: char| !ch.is_ascii_digit() && ch != '-')
                .unwrap_or(rest.len());
            let (code, rest) = rest.split_at(digits);
            let rest = rest.strip_prefix(after)?;
            Some((format!("{head}{rest}"), Some(code.parse().ok()?)))
        })
        .unwrap_or_else(|| (said.to_owned(), None))
}

#[derive(Deserialize)]
struct GoalFrame {
    value: Value,
}

#[derive(Deserialize)]
struct ActiveGoal {
    condition: String,
    iterations: u32,
    last_reason: Option<String>,
}

/// Translates a confirmed goal or explicit null. Retains malformed frames as raw events.
pub(super) fn goal(object: Map<String, Value>) -> Incoming {
    let raw = Value::Object(object);
    match GoalFrame::deserialize(&raw)
        .and_then(|wire| serde_json::from_value::<Option<ActiveGoal>>(wire.value))
    {
        Ok(value) => Incoming::event(Event::Goal(value.map(|goal| Goal {
            objective: goal.condition,
            status: GoalStatus::Active,
            iterations: Some(goal.iterations),
            last_reason: goal.last_reason,
            tokens_used: None,
            token_budget: None,
            elapsed_secs: None,
        }))),
        Err(_) => Incoming::event(Event::Unknown(raw)),
    }
}
