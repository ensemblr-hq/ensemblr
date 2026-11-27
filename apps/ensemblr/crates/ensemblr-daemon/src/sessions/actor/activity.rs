//! The actor's live background work, goal, and progress deadline.

use std::time::Duration;

use ensemblr_core::timeline::SessionNotice;
use ensemblr_core::{HarnessId, message::PromptId};
use ensemblr_harness::{
    AssistantError, Background, BackgroundKind, BackgroundStarted, BackgroundStatus,
    BackgroundTask, Event, Goal, GoalCapability, GoalStatus, Session, SessionCapabilities,
};
use ensemblr_protocol::{BackgroundTaskView, Failure, SessionActivity, StopProblem};
use tokio::time::Instant;

use super::{Actor, Reply};
use crate::sessions::normalize::background_kind;
pub(crate) use ops::ActivityCommand;
pub(in crate::sessions) use ops::{bypasses_send_check, goal_args};

mod ops;

pub(super) struct Activity {
    harness: HarnessId,
    pub(super) view: SessionActivity,
    pub(super) deadline: Option<Instant>,
    clear_pending: Option<PendingClear>,
    /// A sent Claude clear can be confirmed by a null goal.
    pub(super) clear_sent: bool,
}

/// A user clear admitted while the Harness was still running a turn.
struct PendingClear {
    prompt_id: Option<PromptId>,
}

#[derive(Debug, PartialEq, Eq)]
enum Update {
    None,
    Progress,
    Immediate,
}

impl Activity {
    /// Creates an empty registry for `harness` and its current `capabilities`.
    pub(super) fn new(harness: HarnessId, capabilities: SessionCapabilities) -> Self {
        Self {
            view: SessionActivity {
                capabilities,
                ..SessionActivity::default()
            },
            harness,
            deadline: None,
            clear_pending: None,
            clear_sent: false,
        }
    }

    /// Whether background work should hold the same power policy as a turn.
    pub(in crate::sessions) fn keeps_awake(&self) -> bool {
        self.view
            .background
            .iter()
            .any(|row| row.task.status != BackgroundStatus::Paused)
    }

    /// Folds `event` at `now` and returns its publication policy.
    fn observe(&mut self, event: &Event, now: Instant) -> Update {
        let update = match event {
            Event::Background(event) => self.background(event),
            Event::Assistant(message) if message.error == Some(AssistantError::Disconnected) => {
                return self.set_stale(true);
            }
            _ => Update::None,
        };
        let contact = matches!(
            event,
            Event::Background(_) | Event::Goal(_) | Event::Init(_)
        );
        if contact && self.set_stale(false) == Update::Immediate {
            return Update::Immediate;
        }
        if update == Update::Progress {
            self.schedule_progress(now);
        }
        update
    }

    /// Arms a single deadline for progress received at `now`.
    fn schedule_progress(&mut self, now: Instant) {
        self.deadline
            .get_or_insert_with(|| now + Duration::from_secs(1));
    }

    /// Sets `stale` and reports whether the view changed.
    fn set_stale(&mut self, stale: bool) -> Update {
        if self.view.stale == stale {
            return Update::None;
        }
        self.view.stale = stale;
        Update::Immediate
    }

    /// Folds one background message, replacing the live list on a snapshot.
    fn background(&mut self, event: &Background) -> Update {
        match event {
            Background::Started(start) => {
                let task = started(start, self.harness, self.view.capabilities);
                if let Some(row) = self.task_mut(&task.id) {
                    // A snapshot may already hold the richer description.
                    if row.task.call.is_none() {
                        row.task.call = task.call;
                    }
                } else {
                    self.view.background.push(BackgroundTaskView {
                        task,
                        stop_problem: None,
                    });
                }
            }
            Background::Progress {
                id,
                usage,
                last_tool,
                summary,
            } => {
                let Some(row) = self.task_mut(id) else {
                    return Update::None;
                };
                row.task.usage = usage.or(row.task.usage);
                if let Some(last_tool) = last_tool {
                    row.task.last_tool = Some(last_tool.clone());
                }
                if let Some(summary) = summary {
                    row.task.summary = Some(summary.clone());
                }
                return Update::Progress;
            }
            Background::Updated { id, status, error } => {
                let Some(row) = self.task_mut(id) else {
                    return Update::None;
                };
                if row.stop_problem != Some(StopProblem::OutcomeUnknown)
                    && (row.task.status != BackgroundStatus::Stopping || error.is_some())
                {
                    row.task.status = *status;
                    row.stop_problem = error.as_ref().map(|_| StopProblem::Refused);
                }
            }
            Background::Snapshot(tasks) => {
                let snapshot: Vec<_> = tasks
                    .iter()
                    .cloned()
                    .map(|mut task| {
                        if self.view.background.iter().any(|row| {
                            row.task.id == task.id
                                && row.task.status == BackgroundStatus::Stopping
                                && row.stop_problem.is_none()
                        }) {
                            task.status = BackgroundStatus::Stopping;
                        }
                        BackgroundTaskView {
                            task,
                            stop_problem: None,
                        }
                    })
                    .collect();
                if self.view.background == snapshot {
                    return Update::None;
                }
                let lifecycle_changed = self.view.background.len() != snapshot.len()
                    || self
                        .view
                        .background
                        .iter()
                        .zip(&snapshot)
                        .any(|(before, after)| {
                            let before_task = &before.task;
                            let after_task = &after.task;
                            before_task.id != after_task.id
                                || before_task.status != after_task.status
                                || before_task.can_stop != after_task.can_stop
                                || before_task.has_output != after_task.has_output
                                || before.stop_problem != after.stop_problem
                        });
                self.view.background = snapshot;
                return if lifecycle_changed {
                    Update::Immediate
                } else {
                    Update::Progress
                };
            }
            Background::Ended(end) => {
                self.view.background.retain(|row| row.task.id != end.id);
            }
        }
        Update::Immediate
    }

    /// Returns the live row for `id`, when the Harness still reports it.
    fn task_mut(&mut self, id: &str) -> Option<&mut BackgroundTaskView> {
        self.view
            .background
            .iter_mut()
            .find(|row| row.task.id == id)
    }

    /// Starts stopping `id`, returning its previous status. A duplicate
    /// or missing task has no operation. An unsupported stop is refused.
    fn begin_stop(&mut self, id: &str) -> Result<Option<BackgroundStatus>, Failure> {
        if !self.view.capabilities.stop_background {
            return Err(Failure::Unsupported);
        }
        let Some(row) = self.task_mut(id) else {
            return Ok(None);
        };
        if row.task.status == BackgroundStatus::Stopping {
            return Ok(None);
        }
        if !row.task.can_stop {
            return Err(Failure::Unsupported);
        }
        row.stop_problem = None;
        Ok(Some(std::mem::replace(
            &mut row.task.status,
            BackgroundStatus::Stopping,
        )))
    }

    /// Records `problem` for `id` if it is still live. An explicit refusal
    /// restores the previous status. A timeout suppresses retries until a snapshot.
    fn stop_failed(&mut self, id: &str, problem: StopProblem, previous: BackgroundStatus) {
        if let Some(row) = self.task_mut(id) {
            row.stop_problem = Some(problem);
            if problem == StopProblem::Refused {
                row.task.status = previous;
            }
        }
    }

    /// Stores the Harness's `goal` and returns the notice for a lifecycle change.
    fn goal(&mut self, goal: Option<Goal>) -> Option<SessionNotice> {
        let before = std::mem::replace(&mut self.view.goal, goal);
        if self.clear_sent && self.view.goal.is_none() {
            self.clear_sent = false;
            return Some(SessionNotice::GoalCleared);
        }
        goal_notice(
            before.as_ref(),
            self.view.goal.as_ref(),
            self.view.capabilities.goal,
        )
    }
}

/// Builds the live task described by `start`, with the Session's capabilities
/// until the Harness reports task-specific flags in a snapshot.
fn started(
    start: &BackgroundStarted,
    harness: HarnessId,
    capabilities: SessionCapabilities,
) -> BackgroundTask {
    let kind = background_kind(&start.kind);
    let can_stop = capabilities.stop_background
        && !(harness == HarnessId::Codex && kind == BackgroundKind::Subagent);
    BackgroundTask {
        id: start.id.clone(),
        call: (!start.call.is_empty()).then(|| start.call.clone()),
        kind,
        description: start.description.clone(),
        command: start
            .extra
            .get("command")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        started_at: Some(chrono::Utc::now().timestamp_millis()),
        status: BackgroundStatus::Running,
        usage: None,
        last_tool: None,
        summary: None,
        can_stop,
        has_output: capabilities.read_output,
    }
}

/// Returns the notice for a confirmed change from `before` to `after`, if any.
fn goal_notice(
    before: Option<&Goal>,
    after: Option<&Goal>,
    capability: GoalCapability,
) -> Option<SessionNotice> {
    match (before, after) {
        (Some(goal), None) if capability == GoalCapability::SlashCommand => {
            (goal.status != GoalStatus::Complete).then_some(SessionNotice::GoalReached)
        }
        (Some(_), None) => Some(SessionNotice::GoalCleared),
        (before, Some(goal)) if before.is_none_or(|before| before.objective != goal.objective) => {
            Some(SessionNotice::GoalSet {
                objective: goal.objective.clone(),
            })
        }
        (Some(before), Some(after)) if before.status != after.status => match after.status {
            GoalStatus::Complete => Some(SessionNotice::GoalReached),
            GoalStatus::Paused => Some(SessionNotice::GoalPaused),
            GoalStatus::Active if before.status == GoalStatus::Paused => {
                Some(SessionNotice::GoalResumed)
            }
            _ => None,
        },
        _ => None,
    }
}

impl Actor {
    /// Looks up the kind of an ending task before its event removes it.
    pub(super) fn ending_kind(&self, event: &Event) -> Option<BackgroundKind> {
        let Event::Background(Background::Ended(end)) = event else {
            return None;
        };
        self.activity
            .view
            .background
            .iter()
            .find(|row| row.task.id == end.id)
            .map(|row| row.task.kind.clone())
            .or_else(|| {
                self.gate
                    .subagents
                    .contains_key(&end.id)
                    .then_some(BackgroundKind::Subagent)
            })
    }

    /// Publishes the last known activity as stale after contact is lost.
    pub(super) fn lost_activity(&mut self) {
        if self.activity.set_stale(true) == Update::Immediate {
            self.publish_activity();
        }
    }

    /// Folds activity in `event`, publishing lifecycle changes and recording goal notices.
    pub(super) async fn observe_activity(&mut self, event: &Event) {
        let caps = self.session.capabilities();
        let capabilities_changed = self.activity.view.capabilities != caps;
        self.activity.view.capabilities = caps;
        let now = Instant::now();
        let update = self.activity.observe(event, now);
        let (goal_changed, notice) = if let Event::Goal(goal) = event {
            let before = self.activity.view.goal.as_ref();
            let after = goal.as_ref();
            let lifecycle = match (before, after) {
                (Some(before), Some(after)) => {
                    before.objective != after.objective
                        || before.status != after.status
                        || before.token_budget != after.token_budget
                }
                _ => before.is_some() != after.is_some(),
            };
            if !lifecycle && self.activity.view.goal != *goal {
                self.activity.schedule_progress(now);
            }
            (lifecycle, self.activity.goal(goal.clone()))
        } else {
            (false, None)
        };
        if capabilities_changed || update == Update::Immediate || goal_changed {
            self.publish_activity();
        }
        if let Some(notice) = notice {
            self.out
                .record(ensemblr_core::timeline::EntryKind::Notice { notice }, None)
                .await;
        }
    }

    /// Publishes the current activity and disarms any queued progress update.
    pub(super) fn publish_activity(&mut self) {
        self.activity.deadline = None;
        self.out
            .feed
            .update_activity(&self.out.shared.live.hub, self.activity.view.clone());
        self.update_power();
    }

    /// Holds the Machine awake while a turn or background work runs.
    pub(in crate::sessions) fn update_power(&self) {
        let shared = &self.out.shared;
        let running = self.turn_running() || self.activity.keeps_awake();
        let modes = &shared.agent.modes;
        if modes
            .facts(self.out.id)
            .is_some_and(|facts| facts.running != running)
        {
            modes.change(self.out.id, |facts| facts.running = running);
            crate::power::update(shared);
        }
    }
}

#[cfg(test)]
mod tests;
