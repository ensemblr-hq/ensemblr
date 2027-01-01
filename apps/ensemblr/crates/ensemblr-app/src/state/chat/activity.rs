//! Session activity requests and the lifecycle of a visible output tail.

use std::time::Duration;

use ensemblr_client::{
    ActivityBrief, BackgroundStatus, BackgroundTaskView, Client, ClientError, Failure,
    GoalCapability, GoalChange, GoalStatus, SessionCapabilities,
};
use gpui::{Context, Task};

use super::timeline::SessionTimeline;
use crate::model::chat::activity::{Activity, can_pause};
pub(crate) use crate::model::chat::activity::{ActivityPopover, ActivityUi, StopRequest};
use crate::runtime::Io;

#[cfg(test)]
mod tests;

#[cfg(any(test, feature = "ui-snapshots"))]
mod scenes;

const OUTPUT_INTERVAL: Duration = Duration::from_secs(1);

static EMPTY: Activity = Activity {
    goal: None,
    background: Vec::new(),
    foreground_calls: Vec::new(),
    capabilities: SessionCapabilities {
        goal_budget: false,
        goal: GoalCapability::None,
        stop_background: false,
        move_to_background: false,
        read_output: false,
        interrupt_spares_background: false,
    },
    stale: false,
    status: None,
};

/// The state and poll owned by the timeline, independent of the rendered strip.
#[derive(Default)]
pub(super) struct ActivityState {
    ui: ActivityUi,
    poll: Option<Task<()>>,
    output_generation: u64,
    final_read: bool,
    selected_run: Option<String>,
}

impl SessionTimeline {
    /// Last reported activity, or empty while the Session subscription opens.
    pub(crate) fn activity(&self) -> &Activity {
        self.detail().map_or(&EMPTY, |detail| &detail.activity)
    }

    /// Marks from the latest Session summary, including the summary known before subscribing.
    pub(crate) const fn activity_brief(&self) -> &ActivityBrief {
        &self.activity_brief
    }

    /// The popover, selection, tail and request state for this Session's strip.
    pub(crate) const fn activity_ui(&self) -> &ActivityUi {
        &self.activity.ui
    }

    /// Opens or closes a popover and releases any tail hidden by that change.
    pub(crate) fn set_activity_popover(
        &mut self,
        popover: Option<ActivityPopover>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.activity.ui.popover == popover {
            return;
        }
        self.activity.ui.popover = popover;
        if popover == Some(ActivityPopover::GoalEditor) && !self.activity.ui.goal_pending {
            self.activity.ui.goal_failure = None;
        }
        if popover != Some(ActivityPopover::Background) {
            self.reset_output();
            self.activity.ui.selected = None;
            self.activity.selected_run = None;
        }
        cx.notify();
    }

    /// Selects the currently visible run of `task`.
    pub(crate) fn select_background(&mut self, task: &str, cx: &mut Context<'_, Self>) {
        if let Some(run) = self.background_task(task).map(|row| row.run.clone()) {
            self.select_background_run(task, &run, cx);
        }
    }

    /// Selects `task` and its rendered `run` if that run is still visible.
    pub(crate) fn select_background_run(
        &mut self,
        task: &str,
        run: &str,
        cx: &mut Context<'_, Self>,
    ) {
        if self.background_task(task).is_none_or(|row| row.run != run)
            || (self.activity.ui.selected.as_deref() == Some(task)
                && self.activity.selected_run.as_deref() == Some(run))
        {
            return;
        }
        let shown = self.activity.ui.output_shown;
        self.reset_output();
        self.activity.ui.selected = Some(task.to_owned());
        self.activity.selected_run = Some(run.to_owned());
        self.show_background_output(shown, cx);
        cx.notify();
    }

    /// Shows or hides the selected output, starting reads while it is shown.
    pub(crate) fn show_background_output(&mut self, shown: bool, cx: &mut Context<'_, Self>) {
        if self.activity.ui.output_shown == shown {
            return;
        }
        if shown {
            let Some(task) = self.activity.ui.selected.as_deref() else {
                return;
            };
            if self.activity.ui.popover != Some(ActivityPopover::Background)
                || !self.activity().capabilities.read_output
                || !self.background_task(task).is_some_and(|row| {
                    row.task.has_output
                        && Some(row.run.as_str()) == self.activity.selected_run.as_deref()
                })
            {
                return;
            }
            self.activity.ui.output_shown = true;
            self.poll_output(cx);
        } else {
            self.reset_output();
        }
        cx.notify();
    }

    /// Requests a stop for the selected run of `task`, when present.
    pub(crate) fn stop_selected_background(&mut self, task: &str, cx: &mut Context<'_, Self>) {
        if self.activity.ui.selected.as_deref() == Some(task)
            && let Some(run) = self.activity.selected_run.clone()
        {
            self.stop_background(task, &run, cx);
        }
    }

    /// Requests a stop for `task` and its rendered `run`, keeping an accepted stop pending until the feed settles it.
    pub(crate) fn stop_background(&mut self, task: &str, run: &str, cx: &mut Context<'_, Self>) {
        if self.activity().stale
            || !self.activity().capabilities.stop_background
            || !self.background_task(task).is_some_and(|row| {
                row.run == run && row.task.can_stop && row.task.status != BackgroundStatus::Stopping
            })
            || matches!(self.activity.ui.stops.get(task), Some(StopRequest::Pending))
        {
            return;
        }
        let (Some(client), Some(io)) = (self.client.clone(), self.io.as_ref()) else {
            return;
        };
        let task = task.to_owned();
        let session = self.session;
        self.activity
            .ui
            .stops
            .insert(task.clone(), StopRequest::Pending);
        cx.notify();
        let request = task.clone();
        let run = run.to_owned();
        let requested_run = run.clone();
        let stopping = io.run(async move {
            client
                .stop_background(session, request, requested_run)
                .await
        });
        cx.spawn(async move |this, cx| {
            let result = result_code(stopping.await);
            let _closed = this.update(cx, |timeline, cx| {
                timeline.finish_stop(&task, &run, result);
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks the daemon to move the command of the tool call `call` to the
    /// background, while the Harness still runs it in the foreground. Returns
    /// the wait for the refusal, if one comes, or `None` when nothing was asked.
    pub(crate) fn move_to_background(
        &mut self,
        call: &str,
        cx: &mut Context<'_, Self>,
    ) -> Option<Task<Option<ClientError>>> {
        if self.activity().stale
            || !self
                .activity()
                .foreground_calls
                .iter()
                .any(|held| held == call)
            || self.activity.ui.moves.contains(call)
        {
            return None;
        }
        let (client, io) = (self.client.clone()?, self.io.as_ref()?);
        let (session, call, request) = (self.session, call.to_owned(), call.to_owned());
        let moving = io.run(async move { client.move_to_background(session, request).await });
        self.activity.ui.moves.insert(call.clone());
        self.bump();
        cx.notify();
        Some(cx.spawn(async move |this, cx| {
            let refused = moving.await.and_then(Result::err);
            let _closed = this.update(cx, |timeline, cx| {
                timeline.activity.ui.moves.remove(&call);
                timeline.bump();
                cx.notify();
            });
            refused
        }))
    }

    /// Records a refused stop if the same task is still awaiting its reply.
    fn finish_stop(&mut self, task: &str, run: &str, result: Result<(), Failure>) {
        if let Err(failure) = result
            && self.background_task(task).is_some_and(|row| row.run == run)
            && matches!(self.activity.ui.stops.get(task), Some(StopRequest::Pending))
        {
            self.activity
                .ui
                .stops
                .insert(task.to_owned(), StopRequest::Failed(failure));
        }
    }

    /// Submits the requested goal action when the Session supports it.
    /// Whether the request started: the strip's editor submits its form
    /// only when it did, so a change the model declines (contact lost, no
    /// goal support, one already on its way) is never waited for.
    pub(crate) fn change_goal(&mut self, change: GoalChange, cx: &mut Context<'_, Self>) -> bool {
        if !self.can_change_goal(&change) {
            return false;
        }
        let (Some(client), Some(io)) = (self.client.clone(), self.io.as_ref()) else {
            return false;
        };
        let session = self.session;
        self.activity.ui.goal_pending = true;
        self.activity.ui.goal_failure = None;
        cx.notify();
        let changing = io.run(async move { client.change_goal(session, change).await });
        cx.spawn(async move |this, cx| {
            let result = result_code(changing.await);
            let _closed = this.update(cx, |timeline, cx| {
                timeline.activity.ui.goal_pending = false;
                timeline.activity.ui.goal_failure = result.err();
                cx.notify();
            });
        })
        .detach();
        true
    }

    /// Whether `change` can be sent with the last confirmed goal and capabilities.
    fn can_change_goal(&self, change: &GoalChange) -> bool {
        let activity = self.activity();
        if activity.stale || self.activity.ui.goal_pending {
            return false;
        }
        let capability = activity.capabilities.goal;
        match change {
            GoalChange::Set { .. } => capability != GoalCapability::None,
            GoalChange::Clear => {
                capability == GoalCapability::SlashCommand
                    || (capability == GoalCapability::Native && activity.goal.is_some())
            }
            GoalChange::Pause => {
                capability == GoalCapability::Native
                    && can_pause(activity.goal.as_ref().map(|goal| &goal.status))
            }
            GoalChange::Resume => {
                capability == GoalCapability::Native
                    && activity
                        .goal
                        .as_ref()
                        .is_some_and(|goal| goal.status == GoalStatus::Paused)
            }
        }
    }

    /// Accounts for tasks that ended or acquired a stop outcome in the incoming activity.
    pub(super) fn take_activity(&mut self, next: &Activity, cx: &mut Context<'_, Self>) {
        if !next.stale {
            self.take_background_selection(next);
            let before = self.detail.as_ref();
            self.activity.ui.stops.retain(|task, _| {
                let previous = before.and_then(|detail| {
                    detail
                        .activity
                        .background
                        .iter()
                        .find(|row| row.task.id == *task)
                });
                next.background.iter().any(|row| {
                    row.task.id == *task
                        && row.stop_problem.is_none()
                        && previous.is_some_and(|previous| previous.run == row.run)
                })
            });
        }
        self.poll_output(cx);
    }

    /// Keeps the last tail after its run ends and clears selection when an id is reused.
    fn take_background_selection(&mut self, next: &Activity) {
        let (Some(id), Some(run)) = (
            self.activity.ui.selected.as_deref(),
            self.activity.selected_run.as_deref(),
        ) else {
            return;
        };
        let next_row = next.background.iter().find(|row| row.task.id == id);
        if next_row.is_some_and(|row| row.run != run) {
            self.reset_output();
            self.activity.ui.selected = None;
            self.activity.selected_run = None;
        } else if self.activity.ui.output_shown
            && next_row.is_none()
            && self.background_task(id).is_some_and(|row| row.run == run)
        {
            self.activity.final_read = true;
        }
    }

    /// Marks last reported activity unknown after losing its feed.
    pub(super) fn activity_disconnected(&mut self) {
        if let Some(detail) = &mut self.detail {
            detail.activity.stale = true;
        }
        self.activity_brief.stale = true;
        self.bump();
    }

    /// Finds one live task by the Session-scoped `id`.
    fn background_task(&self, id: &str) -> Option<&BackgroundTaskView> {
        self.activity()
            .background
            .iter()
            .find(|row| row.task.id == id)
    }

    /// Clears the selected output and invalidates any reply already on its way.
    fn reset_output(&mut self) {
        self.activity.output_generation += 1;
        self.activity.final_read = false;
        self.activity.ui.output_shown = false;
        self.activity.ui.output = None;
        self.activity.ui.output_pending = false;
        self.activity.ui.output_failure = None;
    }

    /// Returns the task whose visible output can be read now.
    fn output_target(&self) -> Option<(&str, &str)> {
        let ui = &self.activity.ui;
        let task = ui.selected.as_deref()?;
        let run = self.activity.selected_run.as_deref()?;
        (ui.output_shown
            && !self.suspended
            && !self.activity().stale
            && self.activity().capabilities.read_output
            && (self.activity.final_read
                || self.background_task(task).is_some_and(|row| {
                    row.task.has_output
                        && Some(row.run.as_str()) == self.activity.selected_run.as_deref()
                })))
        .then_some((task, run))
    }

    /// Starts the single poll loop. Keeping it through its cooldown also spaces reads
    /// across selections and rapid close and reopen.
    fn poll_output(&mut self, cx: &mut Context<'_, Self>) {
        if self.activity.poll.is_some() || !self.activity.ui.output_shown || self.io.is_none() {
            return;
        }
        let session = self.session;
        self.activity.poll = Some(cx.spawn(async move |this, cx| {
            while let Ok(Some((client, io, (task, run), generation))) =
                this.update(cx, Self::begin_output_read)
            {
                let read =
                    io.run(async move { client.read_background_output(session, task, run).await });
                let result = result_code(read.await);
                if this
                    .update(cx, |timeline, cx| {
                        if timeline.activity.output_generation == generation {
                            timeline.activity.ui.output_pending = false;
                            match result {
                                Ok(output) => {
                                    timeline.activity.ui.output = Some(output);
                                    timeline.activity.ui.output_failure = None;
                                }
                                Err(failure) => timeline.activity.ui.output_failure = Some(failure),
                            }
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    return;
                }
                cx.background_executor().timer(OUTPUT_INTERVAL).await;
            }
            let _closed = this.update(cx, |timeline, _| timeline.activity.poll = None);
        }));
    }

    /// Prepares a read with the client, runtime, task and selection generation that owns the reply.
    fn begin_output_read(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) -> Option<(Client, Io, (String, String), u64)> {
        let (task, run) = self.output_target()?;
        let target = (task.to_owned(), run.to_owned());
        let client = self.client.clone()?;
        let io = self.io.clone()?;
        self.activity.final_read = false;
        self.activity.ui.output_pending = true;
        cx.notify();
        Some((client, io, target, self.activity.output_generation))
    }
}

/// Preserves a daemon refusal code and logs other failures before reducing them to a code.
fn result_code<T>(result: Option<Result<T, ClientError>>) -> Result<T, Failure> {
    match result {
        Some(Ok(value)) => Ok(value),
        Some(Err(ClientError::Daemon(failure))) => Err(failure),
        Some(Err(error)) => {
            tracing::warn!(%error, "Session activity request failed");
            Err(Failure::Internal)
        }
        None => Err(Failure::Internal),
    }
}
