//! Wire payloads for Claude Code's background work and goal.

use std::collections::HashMap;

use ensemblr_harness::{
    Background, BackgroundKind, BackgroundStatus, BackgroundTask, Event, Goal, GoalStatus,
    TaskUsage,
};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::{Incoming, background, typed_event};

/// Latest observed run id per task. Claude can reuse a task id on resume.
#[derive(Debug, Default)]
pub(crate) struct Runs(HashMap<String, String>);

impl Runs {
    /// Returns the latest run reported for task `id`, if one was reported.
    pub(crate) fn get(&self, id: &str) -> Option<&str> {
        self.0.get(id).map(String::as_str)
    }

    /// Records the run ids in a frame and rejects any frame from an older run.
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
        let known_runs = entries.into_iter().filter_map(|entry| {
            Some((
                entry.get("task_id")?.as_str()?,
                entry.get("run_id")?.as_str()?,
            ))
        });
        if known_runs
            .clone()
            .any(|(id, run)| self.0.get(id).is_some_and(|last| run < last.as_str()))
        {
            return false;
        }
        self.0
            .extend(known_runs.map(|(id, run)| (id.to_owned(), run.to_owned())));
        true
    }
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

/// Maps a live wire task to its row. Only shell and Monitor tasks have output.
fn task(wire: SnapshotEntry) -> BackgroundTask {
    let kind = match wire.task_type.as_str() {
        "local_agent" => BackgroundKind::Subagent,
        "local_bash" => BackgroundKind::Shell,
        "monitor" | "monitor_mcp" | "monitor_ws" => BackgroundKind::Monitor,
        "local_workflow" => BackgroundKind::Workflow,
        "mcp_task" => BackgroundKind::McpTask,
        _ => BackgroundKind::Other(wire.task_type),
    };
    BackgroundTask {
        id: wire.task_id,
        run_id: wire.run_id,
        call: wire.tool_use_id,
        has_output: matches!(kind, BackgroundKind::Shell | BackgroundKind::Monitor),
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
