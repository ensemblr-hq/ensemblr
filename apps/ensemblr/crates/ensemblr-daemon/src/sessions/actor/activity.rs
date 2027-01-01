//! The actor's live background work, goal, and progress deadline.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use ensemblr_core::HarnessId;
use ensemblr_core::timeline::{BackgroundPhase, EntryKind, SessionNotice};
use ensemblr_harness::{
    AssistantError, Background, BackgroundEnded, BackgroundKind, BackgroundStarted,
    BackgroundStatus, BackgroundTask, Event, Goal, GoalCapability, GoalStatus, SessionCapabilities,
    background_kind,
};
use ensemblr_protocol::{BackgroundTaskView, Failure, SessionActivity, StopProblem};
use tokio::time::Instant;

use super::{Actor, Reply};
use crate::sessions::normalize;
pub(crate) use ops::ActivityCommand;
pub(super) use ops::ClearReply;
use ops::OutputReads;
pub(in crate::sessions) use ops::{bypasses_send_check, goal_args};

mod foreground;
mod kept;
mod ops;

/// How long an uncertain stop suppresses a deliberate retry without a snapshot.
const STOP_SETTLE: Duration = Duration::from_secs(10);

/// How many snapshot removals to remember for a late lifecycle notification,
/// and how many calls' commands for the tasks they may launch.
const RECENT_TASKS: usize = 64;

pub(super) struct Activity {
    harness: HarnessId,
    pub(super) view: SessionActivity,
    pub(super) deadline: Option<Instant>,
    foreground: VecDeque<BackgroundTaskView>,
    removed: VecDeque<RemovedTask>,
    /// The latest calls' commands, by call id, oldest first. Claude Code and
    /// Muse Code name the call that launched a task, never its command.
    commands: VecDeque<(String, String)>,
    uncertain_stops: HashMap<String, (Instant, BackgroundStatus)>,
    clear_pending: Vec<ClearReply>,
    pub(super) clear_deadline: Option<Instant>,
    pub(super) output: OutputReads,
    /// A sent Claude clear can be confirmed by a null goal.
    pub(super) clear_sent: bool,
    /// The turn that runs, if one does, is a Clear's own.
    pub(super) clear_turn: bool,
}

/// Retains identity and details for late lifecycle frames and the final output read.
struct RemovedTask {
    row: BackgroundTaskView,
    ended: bool,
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
            foreground: VecDeque::new(),
            removed: VecDeque::new(),
            commands: VecDeque::new(),
            uncertain_stops: HashMap::new(),
            clear_pending: Vec::new(),
            clear_deadline: None,
            output: OutputReads::default(),
            clear_sent: false,
            clear_turn: false,
        }
    }

    /// Whether background work, or an end whose output is still to come,
    /// should hold the same power policy as a turn.
    pub(in crate::sessions) fn keeps_awake(&self) -> bool {
        self.view
            .background
            .iter()
            .any(|row| row.task.status != BackgroundStatus::Paused)
            || self.output.holds_end()
    }

    /// Folds `event` at `now`, then lists the calls that hold the turn again.
    /// Returns when to publish the view.
    fn observe(&mut self, event: &Event, now: Instant) -> Update {
        let update = self.fold(event, now);
        self.note_returned(event);
        if self.list_foreground() {
            Update::Immediate
        } else {
            update
        }
    }

    /// Folds `event` at `now` and returns its publication policy.
    fn fold(&mut self, event: &Event, now: Instant) -> Update {
        if let Event::Assistant(message) = event {
            self.remember_commands(message);
        }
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
            Background::Started(start) => self.start_task(start),
            Background::Progress {
                id,
                run_id,
                usage,
                last_tool,
                summary,
            } => {
                let run = run_id.as_deref();
                let replaced = self.observe_run(id, run);
                let Some((row, live)) = self.known_task_mut(id, run) else {
                    return replaced;
                };
                row.task.usage = usage.or(row.task.usage);
                if let Some(last_tool) = last_tool {
                    row.task.last_tool = Some(last_tool.clone());
                }
                if let Some(summary) = summary {
                    row.task.summary = Some(summary.clone());
                }
                if live { Update::Progress } else { Update::None }
            }
            Background::Updated {
                id,
                run_id,
                status,
                is_backgrounded,
                error,
            } => self.update_task(
                id,
                run_id.as_deref(),
                *status,
                *is_backgrounded,
                error.is_some(),
            ),
            Background::Snapshot(tasks) => self.reconcile(tasks),
            Background::Ended(end) => {
                let replaced = self.observe_run(&end.id, end.run_id.as_deref());
                if self.end_task(end) == Update::Immediate {
                    Update::Immediate
                } else {
                    replaced
                }
            }
        }
    }

    /// Removes the ending run from membership and remembers it for a final read.
    fn end_task(&mut self, end: &BackgroundEnded) -> Update {
        let run = end.run_id.as_deref();
        self.take_foreground(&end.id, run);
        if let Some(index) = self
            .view
            .background
            .iter()
            .position(|row| same_run(row, &end.id, run))
        {
            let row = self.view.background.remove(index);
            self.uncertain_stops.remove(&end.id);
            self.remember_removed(row, true);
            return Update::Immediate;
        }
        if let Some(removed) = self
            .removed
            .iter_mut()
            .find(|removed| same_run(&removed.row, &end.id, run))
        {
            removed.ended = true;
        }
        Update::None
    }

    /// Records a start, keeping foreground metadata until it moves.
    /// Returns the publication policy for the resulting view.
    fn start_task(&mut self, start: &BackgroundStarted) -> Update {
        let mut task = started(start, self.harness, self.view.capabilities);
        let replaced_live = self.forget_replaced(&task.id, task.run_id.as_deref());
        if let Some(row) = self.task_mut(&task.id) {
            row.task.call = row.task.call.take().or(task.call);
            row.task.started_at = row.task.started_at.or(task.started_at);
            row.task.command = row.task.command.take().or(task.command);
        } else if start.is_backgrounded == Some(false) {
            self.foreground.retain(|row| row.task.id != task.id);
            self.removed.retain(|removed| {
                !removed.ended || !same_run(&removed.row, &task.id, task.run_id.as_deref())
            });
            if self.foreground.len() == RECENT_TASKS {
                self.foreground.pop_front();
            }
            self.foreground.push_back(live_row(task));
            return if replaced_live {
                Update::Immediate
            } else {
                Update::None
            };
        } else {
            if let Some(previous) = self.take_foreground(&task.id, task.run_id.as_deref()) {
                task = merge_task(task, &previous.task);
            }
            let row = self.reconcile_task(task, None);
            self.view.background.push(row);
        }
        Update::Immediate
    }

    /// Invalidates older rows when a non-membership frame names a newer run.
    fn observe_run(&mut self, id: &str, run: Option<&str>) -> Update {
        if run.is_some() && self.forget_replaced(id, run) {
            Update::Immediate
        } else {
            Update::None
        }
    }

    /// Drops superseded runs of `id` so they cannot be stopped or read.
    ///
    /// The Claude driver discards older run ids before the frames reach this registry.
    fn forget_replaced(&mut self, id: &str, run: Option<&str>) -> bool {
        let replaced =
            |row: &BackgroundTaskView| row.task.id == id && row.task.run_id.as_deref() != run;
        let replaced_live = self.view.background.iter().any(replaced);
        if replaced_live {
            self.uncertain_stops.remove(id);
        }
        self.view.background.retain(|row| !replaced(row));
        self.foreground.retain(|row| !replaced(row));
        self.removed.retain(|removed| !replaced(&removed.row));
        replaced_live
    }

    /// Removes the foreground run of `id` when it moves or ends.
    fn take_foreground(&mut self, id: &str, run: Option<&str>) -> Option<BackgroundTaskView> {
        let index = self
            .foreground
            .iter()
            .position(|row| same_run(row, id, run))?;
        self.foreground.remove(index)
    }

    /// Applies a Harness patch for `id`'s `run`: its new `status`, whether it
    /// `is_backgrounded` and whether that is an `error`. Publishes live
    /// membership or status changes and returns what changed.
    fn update_task(
        &mut self,
        id: &str,
        run: Option<&str>,
        status: Option<BackgroundStatus>,
        is_backgrounded: Option<bool>,
        error: bool,
    ) -> Update {
        let replaced = self.observe_run(id, run);
        if status.is_none() && is_backgrounded != Some(true) {
            return replaced;
        }
        if is_backgrounded == Some(true)
            && let Some(row) = self.take_foreground(id, run)
        {
            self.view.background.push(row);
        }
        if self.known_task_mut(id, run).is_none() {
            return replaced;
        }
        let uncertain = self
            .uncertain_stops
            .get_mut(id)
            .map(|(_, before_stop)| *before_stop = status.unwrap_or(*before_stop))
            .is_some();
        let Some((row, live)) = self.known_task_mut(id, run) else {
            return Update::None;
        };
        if let Some(status) = status
            && !uncertain
            && (row.task.status != BackgroundStatus::Stopping || error)
        {
            row.task.status = status;
            if row.stop_problem != Some(StopProblem::OutcomeUnknown) || error {
                row.stop_problem = error.then_some(StopProblem::Refused);
            }
        }
        if live {
            Update::Immediate
        } else {
            Update::None
        }
    }

    /// Replaces membership in snapshot order, retaining metadata missing from each row.
    fn reconcile(&mut self, tasks: &[BackgroundTask]) -> Update {
        let before = std::mem::take(&mut self.view.background);
        let mut by_id: HashMap<_, _> = before
            .iter()
            .map(|row| (row.task.id.as_str(), row))
            .collect();
        let snapshot: Vec<_> = tasks
            .iter()
            .cloned()
            .map(|task| {
                self.forget_replaced(&task.id, task.run_id.as_deref());
                let known = by_id.remove(task.id.as_str());
                if known.is_some_and(|row| row.task.run_id != task.run_id) {
                    self.uncertain_stops.remove(&task.id);
                }
                let known = known.filter(|row| same_run(row, &task.id, task.run_id.as_deref()));
                self.reconcile_task(task, known)
            })
            .collect();
        for removed in before
            .iter()
            .filter(|row| by_id.contains_key(row.task.id.as_str()))
        {
            self.uncertain_stops.remove(&removed.task.id);
            self.remember_removed(removed.clone(), false);
        }
        let update = snapshot_update(&before, &snapshot);
        self.view.background = snapshot;
        update
    }

    /// Merges `task` into a matching row and settles any uncertain stop for its id.
    fn reconcile_task(
        &mut self,
        task: BackgroundTask,
        known: Option<&BackgroundTaskView>,
    ) -> BackgroundTaskView {
        let run = task.run_id.as_deref();
        let foreground = self.take_foreground(&task.id, run);
        let unknown = self.uncertain_stops.remove(&task.id);
        let removed = self
            .removed
            .iter()
            .position(|removed| same_run(&removed.row, &task.id, run));
        let removed = removed
            .and_then(|index| self.removed.remove(index))
            .filter(|task| run.is_some() && !task.ended);
        let Some(previous) = known
            .or(foreground.as_ref())
            .or(removed.as_ref().map(|task| &task.row))
        else {
            return live_row(task);
        };
        let explicit_status = task.status;
        let mut task = merge_task(task, &previous.task);
        if let Some((_, before_stop)) = unknown
            && explicit_status == BackgroundStatus::Running
        {
            task.status = before_stop;
        }
        BackgroundTaskView {
            task,
            run: previous.run.clone(),
            stop_problem: previous
                .stop_problem
                .filter(|problem| *problem != StopProblem::OutcomeUnknown),
        }
    }

    /// Returns the row for `id` and `run`, and whether it is visible.
    fn known_task_mut(
        &mut self,
        id: &str,
        run: Option<&str>,
    ) -> Option<(&mut BackgroundTaskView, bool)> {
        self.view
            .background
            .iter_mut()
            .map(|row| (row, true))
            .chain(self.foreground.iter_mut().map(|row| (row, false)))
            .find(|(row, _)| same_run(row, id, run))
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

    /// Records `problem` and restores `previous` immediately for a refusal.
    /// An uncertain stop settles on a snapshot or ten seconds after `now`.
    fn stop_failed(
        &mut self,
        id: &str,
        problem: StopProblem,
        previous: BackgroundStatus,
        now: Instant,
    ) {
        if let Some(row) = self.task_mut(id) {
            row.stop_problem = Some(problem);
            if problem == StopProblem::Refused {
                row.task.status = previous;
            } else {
                self.uncertain_stops
                    .insert(id.to_owned(), (now + STOP_SETTLE, previous));
            }
        }
    }

    /// Returns the next uncertain stop's settling deadline.
    pub(super) fn stop_deadline(&self) -> Option<Instant> {
        self.uncertain_stops
            .values()
            .map(|(deadline, _)| *deadline)
            .min()
    }

    /// Restores a retryable status for each uncertain stop whose deadline has passed.
    fn settle_stops(&mut self, now: Instant) {
        let mut pending = std::mem::take(&mut self.uncertain_stops);
        pending.retain(|id, (deadline, previous)| {
            if *deadline > now {
                return true;
            }
            if let Some(row) = self.task_mut(id) {
                row.task.status = *previous;
            }
            false
        });
        self.uncertain_stops = pending;
    }

    /// Keeps `row` after removal, with whether it already has an end entry.
    fn remember_removed(&mut self, row: BackgroundTaskView, ended: bool) {
        if self.removed.len() == RECENT_TASKS {
            self.removed.pop_front();
        }
        self.removed.push_back(RemovedTask { row, ended });
    }

    /// Returns the details of `end` before folding it, including foreground Subagents.
    fn ending_task(&self, end: &BackgroundEnded) -> Option<&BackgroundTaskView> {
        let matches = |row: &&BackgroundTaskView| same_run(row, &end.id, end.run_id.as_deref());
        self.view
            .background
            .iter()
            .chain(
                self.removed
                    .iter()
                    .filter(|task| !task.ended)
                    .map(|task| &task.row),
            )
            .chain(self.foreground.iter().filter(|row| {
                row.task.kind == BackgroundKind::Subagent
                    && (end.call.is_some() || row.task.call.is_some())
            }))
            .find(matches)
    }

    /// Finds the visible `id` with the supplied daemon run token.
    fn live_run(&self, id: &str, run: &str) -> Option<&BackgroundTaskView> {
        self.view
            .background
            .iter()
            .find(|row| row.task.id == id && row.run == run)
    }

    /// Finds a live or just-ended task that still owns the output for `id`.
    fn readable_run(&self, id: &str, run: &str) -> Option<&BackgroundTaskView> {
        self.live_run(id, run).or_else(|| {
            self.removed
                .iter()
                .map(|task| &task.row)
                .find(|row| row.task.id == id && row.run == run)
        })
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

/// Whether `row` is the same Harness task and run as the supplied identifiers.
fn same_run(row: &BackgroundTaskView, id: &str, run: Option<&str>) -> bool {
    row.task.id == id && row.task.run_id.as_deref() == run
}

/// Wraps a task with a token unique to this run and Harness attachment.
fn live_row(task: BackgroundTask) -> BackgroundTaskView {
    BackgroundTaskView {
        task,
        run: uuid::Uuid::now_v7().to_string(),
        stop_problem: None,
    }
}

/// Fills in metadata omitted from a snapshot with values from the known row.
/// A snapshot's default Running status carries no transition. Live status
/// patches report an explicit return to Running.
fn merge_task(mut task: BackgroundTask, previous: &BackgroundTask) -> BackgroundTask {
    if task.description.is_empty() {
        task.description.clone_from(&previous.description);
    }
    task.call = task.call.or_else(|| previous.call.clone());
    task.started_at = task.started_at.or(previous.started_at);
    task.usage = task.usage.or(previous.usage);
    task.last_tool = task.last_tool.or_else(|| previous.last_tool.clone());
    task.summary = task.summary.or_else(|| previous.summary.clone());
    task.command = task.command.or_else(|| previous.command.clone());
    if task.status == BackgroundStatus::Running {
        task.status = previous.status;
    }
    task
}

/// Returns when a snapshot change should publish, given both ordered views.
fn snapshot_update(before: &[BackgroundTaskView], after: &[BackgroundTaskView]) -> Update {
    if before == after {
        Update::None
    } else if before.len() != after.len()
        || before.iter().zip(after).any(|(old, new)| {
            old.run != new.run
                || old.task.status != new.task.status
                || old.task.can_stop != new.task.can_stop
                || old.task.has_output != new.task.has_output
                || old.stop_problem != new.stop_problem
        })
    {
        Update::Immediate
    } else {
        Update::Progress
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
    let has_output =
        capabilities.read_output && matches!(kind, BackgroundKind::Shell | BackgroundKind::Monitor);
    BackgroundTask {
        id: start.id.clone(),
        run_id: start.run_id.clone(),
        call: start.call.clone(),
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
        has_output,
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
    /// Builds an Ended entry for known background work or a correlated Subagent.
    pub(super) fn background_end(&self, end: BackgroundEnded) -> Option<super::Change> {
        let task = self.activity.ending_task(&end);
        let subagent = end.call.is_some() && self.gate.subagents.contains_key(&end.id);
        (task.is_some() || subagent).then(|| {
            let kept = self.kept_run(&end, task);
            normalize::background_end(end, task, subagent, kept, &self.redactor())
        })
    }

    /// Returns the tokens already recorded in background history before a membership change.
    fn recorded_background(&self, event: &Event) -> Option<std::collections::HashSet<String>> {
        if !matches!(
            event,
            Event::Background(
                Background::Started(_)
                    | Background::Snapshot(_)
                    | Background::Updated {
                        is_backgrounded: Some(true),
                        ..
                    }
            )
        ) {
            return None;
        }
        Some(
            self.activity
                .view
                .background
                .iter()
                .chain(self.activity.removed.iter().map(|removed| &removed.row))
                .map(|row| row.run.clone())
                .collect(),
        )
    }

    /// Records a Started entry for each newly visible non-Subagent run.
    async fn record_background_starts(&mut self, recorded: &std::collections::HashSet<String>) {
        for row in &self.activity.view.background {
            let task = &row.task;
            if task.kind != BackgroundKind::Subagent && !recorded.contains(&row.run) {
                let name = task.title().unwrap_or_default();
                self.out
                    .record(
                        EntryKind::Background {
                            id: task.id.clone(),
                            kind: task.kind.clone(),
                            description: normalize::kept_words(name, &self.redactor()),
                            run: Some(row.run.clone()),
                            phase: BackgroundPhase::Started,
                        },
                        None,
                    )
                    .await;
            }
        }
    }

    /// Publishes stops that have become retryable without a Harness reply.
    pub(super) fn settle_background_stops(&mut self) {
        self.activity.settle_stops(Instant::now());
        self.publish_activity();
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
        let recorded = self.recorded_background(event);
        let now = Instant::now();
        let update = self.activity.observe(event, now);
        if let Some(recorded) = recorded {
            self.record_background_starts(&recorded).await;
        }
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
                .record(
                    EntryKind::Notice {
                        notice,
                        detail: None,
                    },
                    None,
                )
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
