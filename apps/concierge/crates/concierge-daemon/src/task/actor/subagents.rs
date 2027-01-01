//! The Subagents Claude starts in the Task (ADR 0053).
//!
//! A Subagent runs from the `Agent` call that starts it until its result,
//! which comes one of two ways: as the call's own result, or, since Claude
//! Code 2.1.29x starts every Subagent in the background, as the
//! notification that it ended, often after Claude's turn did. Claude Code
//! then starts a turn of its own to hand Claude each such report. The Task
//! stays at work until every Subagent has ended and every report has been
//! handed over, and Stop stops the Subagents.

use std::mem;
use std::time::Duration;

use concierge_core::Harness;
use concierge_event::TaskActivity;
use concierge_protocol::{Failure, FailureKind, PromptAgent, RunningSubagent, Update};
use ensemblr_harness::{
    AssistantMessage, BackgroundEnded, BackgroundOutcome, BackgroundStarted, ContentBlock, STOPPED,
    UserMessage, starts_subagent,
};
use serde_json::Value;
use tokio::time::{Instant, timeout, timeout_at};

use super::ending::WIND_DOWN;
use super::{Actor, Slot, describe};

/// What a failed Subagent's call reads as when Claude Code gave no reason.
const FAILED_WITHOUT_REASON: &str = "The Subagent failed without saying why.";

/// How long the Task waits for the turn Claude Code starts to hand Claude
/// a Subagent's report. Claude Code starts it at once; a turn that hasn't
/// started by then isn't coming.
const REPORT_WAIT: Duration = Duration::from_secs(10);

/// A Subagent that is running.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Running {
    /// The `Agent` call that started it.
    call: String,
    /// The Subagent that made that call, for one a Subagent started.
    parent: Option<String>,
    /// Claude Code's id for it, once Claude Code said it started: what
    /// stopping it takes, and what its permission requests name.
    id: Option<String>,
    /// A few words on its work, when the call or Claude Code gave any.
    description: Option<String>,
}

impl Running {
    /// What a prompt of it says of who is asking, on `harness`.
    fn asking(&self, harness: Harness) -> PromptAgent {
        PromptAgent {
            call: self.call.clone(),
            description: self.description.clone(),
            harness,
        }
    }
}

/// The Subagents running in the Task's `claude`, in the order they
/// started, and the reports of those that ended that Claude still has to
/// be handed.
#[derive(Debug, Default)]
pub(super) struct Subagents {
    running: Vec<Running>,
    /// How many Subagents Claude started ended in the background without
    /// Claude Code having handed Claude their report yet. It hands each in
    /// a turn of its own, or in the turn under way.
    reports: u32,
    /// When the Task stops waiting for the next report's turn to start.
    pub(super) reports_by: Option<Instant>,
    /// When the Task's `claude` is stopped if the Subagents the user
    /// stopped haven't all ended by then.
    pub(super) stop_by: Option<Instant>,
}

impl Subagents {
    /// Whether one runs, or a report of one waits for Claude.
    pub(super) fn is_busy(&self) -> bool {
        !self.running.is_empty() || self.reports > 0
    }

    /// Whether the one that the call `call` started runs.
    pub(super) fn runs(&self, call: &str) -> bool {
        self.get(call).is_some()
    }

    /// Those running, in the order they started. Each can be stopped by
    /// itself once Claude Code gave its id, when `stops_one` says that the
    /// Harness can do that.
    pub(super) fn running(&self, stops_one: bool) -> impl Iterator<Item = RunningSubagent> {
        self.running.iter().map(move |running| RunningSubagent {
            call: running.call.clone(),
            stoppable: stops_one && running.id.is_some(),
        })
    }

    /// Who a prompt of the Subagent Claude Code knows as `id` says is asking,
    /// on `harness`.
    pub(super) fn asking(&self, id: &str, harness: Harness) -> Option<PromptAgent> {
        self.running
            .iter()
            .find(|running| running.id.as_deref() == Some(id))
            .map(|running| running.asking(harness))
    }

    /// [`Subagents::asking`] of the Subagent that the call `call` started. Of
    /// one that ended and goes on with a follow-up only the call is known.
    pub(super) fn asking_under(&self, call: &str, harness: Harness) -> PromptAgent {
        self.get(call).map_or_else(
            || PromptAgent {
                call: call.to_owned(),
                description: None,
                harness,
            },
            |running| running.asking(harness),
        )
    }

    /// Whether the Subagent Claude Code knows as `id` runs.
    pub(super) fn runs_as(&self, id: &str) -> bool {
        self.running
            .iter()
            .any(|running| running.id.as_deref() == Some(id))
    }

    fn get(&self, call: &str) -> Option<&Running> {
        self.running.iter().find(|running| running.call == call)
    }

    /// `call` starts a Subagent, made by the Subagent `parent` or by Claude
    /// when that is `None`, for the work `description` says. Whether that is
    /// news.
    pub(super) fn called(
        &mut self,
        call: &str,
        parent: Option<&str>,
        description: Option<&str>,
    ) -> bool {
        if self.get(call).is_some() {
            return false;
        }
        self.running.push(Running {
            call: call.to_owned(),
            parent: parent.map(str::to_owned),
            id: None,
            description: description.map(str::to_owned),
        });
        true
    }

    /// Claude Code started `started`, which is a Subagent's work if its
    /// call is one, or it says so. Returns whether that is news: the
    /// Subagent, or the id that it can be stopped by.
    fn started(&mut self, started: &BackgroundStarted) -> bool {
        let Some(call) = &started.call else {
            return false;
        };
        if let Some(running) = self
            .running
            .iter_mut()
            .find(|running| &running.call == call)
        {
            let news = running.id.as_ref() != Some(&started.id);
            running.id = Some(started.id.clone());
            return news;
        }
        if !started.is_subagent() {
            return false;
        }
        self.running.push(Running {
            call: call.clone(),
            parent: None,
            id: Some(started.id.clone()),
            description: Some(started.description.clone()).filter(|text| !text.is_empty()),
        });
        true
    }

    /// The Subagent `call` ended, and the Subagents it started with it:
    /// they come off the list, if they were on it, the one of `call` first.
    fn ended(&mut self, call: &str) -> Vec<Running> {
        let mut ended: Vec<Running> = Vec::new();
        let mut ending = vec![call.to_owned()];
        while let Some(call) = ending.pop() {
            let (gone, kept): (Vec<Running>, Vec<Running>) = mem::take(&mut self.running)
                .into_iter()
                .partition(|running| {
                    running.call == call || running.parent.as_deref() == Some(call.as_str())
                });
            self.running = kept;
            ending.extend(
                gone.iter()
                    .filter(|running| running.call != call)
                    .map(|running| running.call.clone()),
            );
            ended.extend(gone);
        }
        ended
    }

    /// A report of a Subagent that ended waits for the turn that hands it
    /// to Claude; `turn` says whether a turn is under way.
    fn report_due(&mut self, turn: bool) {
        self.reports = self.reports.saturating_add(1);
        if !turn {
            self.reports_by
                .get_or_insert_with(|| Instant::now() + REPORT_WAIT);
        }
    }

    /// A turn started, which hands Claude the reports waiting.
    pub(super) fn turn_started(&mut self) {
        self.reports_by = None;
    }

    /// A turn ended, having handed Claude one report, if any waited. The
    /// next waits for a turn of its own. A turn the user interrupted
    /// leaves none: they asked for the work to stop.
    pub(super) fn turn_ended(&mut self, interrupted: bool) {
        self.reports = if interrupted {
            0
        } else {
            self.reports.saturating_sub(1)
        };
        self.reports_by = (self.reports > 0).then(|| Instant::now() + REPORT_WAIT);
    }

    /// The ids Claude Code gave the running Subagents, for stopping them.
    fn ids(&self) -> Vec<String> {
        self.running
            .iter()
            .filter_map(|running| running.id.clone())
            .collect()
    }

    /// Forgets them all, and their reports, as when their `claude`
    /// stopped. Whether any ran.
    fn clear(&mut self) -> bool {
        self.stop_by = None;
        self.reports = 0;
        self.reports_by = None;
        !mem::take(&mut self.running).is_empty()
    }
}

impl Actor {
    /// Notes the Subagents the `Agent` calls in `message` start. Called
    /// before the calls are recorded, so a client sees each one running as
    /// it sees the call.
    pub(super) fn subagents_called(&mut self, message: &AssistantMessage) {
        // Pi has no Subagents (ADR 0089): a call named `Agent` is an
        // extension's tool like any other.
        if !self.task.harness().has_subagents() {
            return;
        }
        let parent = message.parent_tool_use_id.as_deref();
        let mut news = false;
        for block in &message.message.content {
            if let ContentBlock::ToolUse {
                id, name, input, ..
            } = block
                && starts_subagent(name)
            {
                let description = input.get("description").and_then(Value::as_str);
                news |= self.subagents.called(id, parent, description);
            }
        }
        if news {
            self.subagents_changed();
        }
    }

    /// Claude Code started work beside the conversation; a Subagent's
    /// gives the id that stops it.
    pub(super) fn background_started(&mut self, started: &BackgroundStarted) {
        if self.subagents.started(started) {
            self.subagents_changed();
        }
    }

    /// Keeps out of `activities`, the results in `message`, the result of
    /// an `Agent` call whose Subagent went on in the background: it only
    /// says so, and Claude Code says not to show it. The Subagent's end
    /// records the call's real result. Any other result of an `Agent`
    /// call ends its Subagent, which the caller hears about from
    /// [`Actor::subagents_answered`] once the result is recorded.
    pub(super) fn without_launches(
        &self,
        message: &UserMessage,
        activities: Vec<TaskActivity>,
    ) -> Vec<TaskActivity> {
        if !message.launched_in_background() {
            return activities;
        }
        activities
            .into_iter()
            .filter(|activity| {
                !matches!(activity, TaskActivity::ToolFinished { call, .. }
                    if self.subagents.get(call).is_some())
            })
            .collect()
    }

    /// The results in `message` were recorded; the Subagents whose calls
    /// they answer ended, unless they went on in the background.
    pub(super) async fn subagents_answered(&mut self, message: &UserMessage) {
        if message.launched_in_background() {
            return;
        }
        let mut ended = Vec::new();
        for block in &message.message.content {
            if let ContentBlock::ToolResult { tool_use_id, .. } = block {
                ended.extend(self.subagents.ended(tool_use_id));
            }
        }
        if !ended.is_empty() {
            self.subagents_ended(&ended).await;
        }
    }

    /// Work beside the conversation ended. A Subagent's end is its call's
    /// result: its final answer once it completed, and what went wrong if
    /// it failed. One that was stopped gets none, so it reads as stopped.
    /// Claude Code then hands Claude its report in a turn. Correlates only a
    /// notification that names its launching call. Only an unstopped top-level
    /// Subagent owes a report to the main thread.
    pub(super) async fn background_ended(&mut self, ended: BackgroundEnded) {
        let Some(running) = ended
            .call
            .as_deref()
            .and_then(|call| self.subagents.get(call))
            .cloned()
        else {
            return;
        };
        let finished = match ended.outcome {
            BackgroundOutcome::Completed => Some((ended.summary, false)),
            BackgroundOutcome::Stopped => None,
            BackgroundOutcome::Failed | BackgroundOutcome::Other(_) => {
                let reason = if ended.summary.trim().is_empty() {
                    FAILED_WITHOUT_REASON.to_owned()
                } else {
                    ended.summary
                };
                Some((reason, true))
            }
        };
        if let Some((output, failed)) = finished {
            let task = self.task.id();
            self.record_activities(vec![TaskActivity::ToolFinished {
                task,
                call: running.call.clone(),
                output,
                failed,
                refused: false,
                subagent: running.parent.clone(),
                cause: None,
            }])
            .await;
        }
        if running.parent.is_none() && self.subagents.stop_by.is_none() && !self.stop_hold.holds() {
            self.subagents.report_due(self.turn.started);
        }
        let ended = self.subagents.ended(&running.call);
        self.subagents_ended(&ended).await;
    }

    /// Stops every running Subagent the user asked to stop. While a turn
    /// runs, interrupting it stops them all, unless the Harness leaves them
    /// running; otherwise each is stopped by itself. A Harness that can't
    /// stop one Subagent stops them all with the turn, whose end closes their
    /// calls (ADR 0087). Claude Code reports each one
    /// stopped; those that haven't ended within [`WIND_DOWN`] stop with the Task's `claude`. One that
    /// refuses the request may have ended on its own a moment ago.
    pub(super) async fn stop_subagents(&mut self) {
        if self.subagents.running.is_empty() {
            return;
        }
        self.refuse_held(STOPPED, |waiting| waiting.agent.is_some())
            .await;
        let deadline = Instant::now() + WIND_DOWN;
        let spared = matches!(
            &self.session,
            Slot::Running(session) if session.capabilities().interrupt_spares_background
        );
        let covered = self.turn.is_running() && !spared;
        let ids = if covered || !self.task.harness().stops_one_subagent() {
            Vec::new()
        } else {
            self.subagents.ids()
        };
        if let Slot::Running(session) = &mut self.session {
            for id in ids {
                match timeout_at(deadline, session.stop_background(&id)).await {
                    Ok(Ok(())) => {}
                    Ok(Err(error)) => {
                        tracing::info!(task = %self.task.id(), error = %describe(&error), "couldn't stop a Subagent");
                    }
                    Err(_) => {
                        tracing::info!(task = %self.task.id(), "claude didn't take stopping the Subagents in time");
                        break;
                    }
                }
            }
        }
        self.subagents.stop_by.get_or_insert(deadline);
    }

    /// The Subagents the user stopped haven't all ended by the deadline.
    /// What `claude` already said is read first, since they may have ended
    /// in it; if they haven't, `claude` is stopped.
    pub(super) async fn subagents_overdue(&mut self) {
        self.read_what_was_said(|actor| actor.subagents.stop_by.is_some())
            .await;
        if self.subagents.stop_by.take().is_some() && !self.subagents.running.is_empty() {
            tracing::warn!(task = %self.task.id(), "Subagents didn't stop; stopping claude");
            self.force_stop().await;
        }
    }

    /// The turn that would hand Claude a Subagent's report hasn't started.
    /// What `claude` already said is read first; if no turn started in it,
    /// the Task stops waiting for the reports.
    pub(super) async fn reports_overdue(&mut self) {
        self.read_what_was_said(|actor| actor.subagents.reports_by.is_some())
            .await;
        if self.subagents.reports_by.take().is_some() {
            tracing::info!(task = %self.task.id(), "no turn came for the Subagents' reports");
            self.subagents.reports = 0;
            self.settle_status();
            self.restart_if_stale().await;
        }
    }

    /// Forgets the Subagents, whose `claude` stopped with them, and tells
    /// clients. The caller withdraws what waits and settles the status.
    pub(super) fn forget_subagents(&mut self) {
        if self.subagents.clear() {
            self.broadcast_subagents();
        }
    }

    /// The Subagents in `ended` ended: what they asked the user goes, so do
    /// the calls the hook let them make and they never made, and clients
    /// hear it. Once none runs, messages held while the user
    /// stopped them go to Claude, unless a stopped run is still ending, whose
    /// Result delivers them. A `claude` waiting to move to the Task's model
    /// can, once nothing else holds it.
    async fn subagents_ended(&mut self, ended: &[Running]) {
        let ids: Vec<&str> = ended
            .iter()
            .filter_map(|running| running.id.as_deref())
            .collect();
        self.withdraw_prompts_of(&ids).await;
        self.allowances.retain(|_, allowance| {
            allowance
                .agent
                .as_deref()
                .is_none_or(|agent| !ids.contains(&agent))
        });
        self.subagents_changed();
        if !self.subagents.running.is_empty() {
            return;
        }
        if self.subagents.stop_by.take().is_some()
            && self.turn.stop_by.is_none()
            && !self.stop_hold.winding_down()
        {
            let held = mem::take(&mut self.turn.held);
            self.deliver_held(held).await;
        }
        self.restart_if_stale().await;
    }

    /// Tells clients which Subagents run, and settles the status.
    pub(super) fn subagents_changed(&mut self) {
        self.broadcast_subagents();
        self.settle_status();
    }

    /// Tells clients which Subagents run.
    fn broadcast_subagents(&mut self) {
        self.broadcast(&Update::SubagentsChanged {
            running: self.running_subagents(),
        });
    }

    /// Every Subagent at work in the Task: its Harness's own, then the agents
    /// the Task's agent started on any Harness.
    pub(super) fn running_subagents(&self) -> Vec<RunningSubagent> {
        let stops_one = self.task.harness().stops_one_subagent();
        self.subagents
            .running(stops_one)
            .chain(self.agents.running())
            .collect()
    }

    /// Stops the Subagent of the Task's own Harness that the call `call`
    /// started, and no other. Its end arrives as any other's does. One that
    /// ended already is left as it is.
    ///
    /// # Errors
    ///
    /// When the Harness can't stop one by itself yet, or didn't take it.
    pub(super) async fn stop_native_subagent(&mut self, call: &str) -> Result<(), Failure> {
        let Some(running) = self.subagents.get(call) else {
            return Ok(());
        };
        let agent = self.task.harness().agent();
        let id = running
            .id
            .clone()
            .filter(|_| self.task.harness().stops_one_subagent())
            .ok_or_else(|| {
                Failure::new(
                    FailureKind::InvalidRequest,
                    format!("{agent} can't stop this Subagent by itself. Stop the Task instead."),
                )
            })?;
        let Slot::Running(session) = &mut self.session else {
            return Ok(());
        };
        let problem = match timeout(WIND_DOWN, session.stop_background(&id)).await {
            Ok(Ok(())) => return Ok(()),
            Ok(Err(error)) => describe(&error),
            Err(_) => "it didn't answer in time".to_owned(),
        };
        Err(Failure::new(
            FailureKind::Internal,
            format!("Couldn't stop the Subagent. ({problem})"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::Harness;
    use ensemblr_harness::BackgroundStarted;
    use serde_json::json;

    use super::Subagents;

    fn started(id: &str, call: &str, kind: &str) -> BackgroundStarted {
        serde_json::from_value(json!({
            "task_id": id,
            "tool_use_id": call,
            "task_type": kind,
            "description": "Read alpha",
        }))
        .unwrap()
    }

    fn calls(subagents: &[super::Running]) -> Vec<&str> {
        subagents
            .iter()
            .map(|running| running.call.as_str())
            .collect()
    }

    /// The calls of the Subagents under way.
    fn under_way(subagents: &Subagents) -> Vec<String> {
        subagents
            .running(true)
            .map(|running| running.call)
            .collect()
    }

    #[test]
    fn a_subagent_can_be_stopped_by_itself_once_its_harness_gave_its_id() {
        let mut subagents = Subagents::default();
        subagents.called("toolu_a", None, Some("Read alpha"));
        let stoppable = |subagents: &Subagents, stops_one| {
            subagents
                .running(stops_one)
                .map(|running| running.stoppable)
                .collect::<Vec<_>>()
        };

        assert_eq!(stoppable(&subagents, true), [false]);
        subagents.started(&started("a1", "toolu_a", "local_agent"));
        assert_eq!(stoppable(&subagents, true), [true]);
        assert_eq!(stoppable(&subagents, false), [false]);

        let asking = subagents.asking("a1", Harness::ClaudeCode).unwrap();
        assert_eq!(asking.call, "toolu_a");
        assert_eq!(asking.description.as_deref(), Some("Read alpha"));
        assert!(subagents.asking("a2", Harness::ClaudeCode).is_none());
    }

    #[test]
    fn a_subagent_runs_from_its_call_until_it_ends_and_keeps_its_place() {
        let mut subagents = Subagents::default();

        assert!(subagents.called("toolu_a", None, None));
        assert!(subagents.called("toolu_b", None, None));
        assert!(!subagents.called("toolu_a", None, None));
        assert!(subagents.started(&started("a1", "toolu_a", "local_agent")));
        assert!(!subagents.started(&started("a1", "toolu_a", "local_agent")));

        assert_eq!(under_way(&subagents), ["toolu_a", "toolu_b"]);
        assert_eq!(subagents.ids(), ["a1"]);
        assert!(subagents.runs_as("a1") && !subagents.runs_as("a2"));
        assert_eq!(calls(&subagents.ended("toolu_a")), ["toolu_a"]);
        assert_eq!(calls(&subagents.ended("toolu_a")), Vec::<&str>::new());
        assert_eq!(under_way(&subagents), ["toolu_b"]);
    }

    #[test]
    fn work_claude_code_says_is_a_subagent_runs_even_without_its_call() {
        let mut subagents = Subagents::default();

        assert!(!subagents.started(&started("b1", "toolu_bash", "local_bash")));
        assert!(subagents.started(&started("a1", "toolu_a", "local_agent")));

        assert_eq!(under_way(&subagents), ["toolu_a"]);
    }

    #[test]
    fn a_subagent_ends_with_the_subagents_it_started() {
        let mut subagents = Subagents::default();
        subagents.called("toolu_outer", None, None);
        subagents.called("toolu_inner", Some("toolu_outer"), None);
        subagents.called("toolu_innermost", Some("toolu_inner"), None);
        subagents.called("toolu_other", None, None);

        let ended = subagents.ended("toolu_outer");

        assert_eq!(
            calls(&ended),
            ["toolu_outer", "toolu_inner", "toolu_innermost"]
        );
        assert_eq!(under_way(&subagents), ["toolu_other"]);
    }

    #[test]
    fn reports_keep_it_busy_until_a_turn_hands_each_over() {
        let mut subagents = Subagents::default();
        subagents.called("toolu_a", None, None);
        subagents.ended("toolu_a");

        subagents.report_due(false);
        subagents.report_due(false);
        assert!(subagents.is_busy() && subagents.reports_by.is_some());
        subagents.turn_started();
        assert!(subagents.reports_by.is_none());
        subagents.turn_ended(false);
        assert!(subagents.is_busy() && subagents.reports_by.is_some());
        subagents.turn_started();
        subagents.turn_ended(false);
        assert!(!subagents.is_busy() && subagents.reports_by.is_none());
        // A turn that hands over nothing leaves nothing behind.
        subagents.turn_ended(false);
        assert!(!subagents.is_busy());
    }

    #[test]
    fn an_interrupted_turn_leaves_no_report_due() {
        let mut subagents = Subagents::default();
        subagents.report_due(false);
        subagents.report_due(false);

        subagents.turn_ended(true);

        assert!(!subagents.is_busy() && subagents.reports_by.is_none());
    }

    #[test]
    fn a_report_due_during_a_turn_waits_for_it_without_a_deadline() {
        let mut subagents = Subagents::default();

        subagents.report_due(true);

        assert!(subagents.is_busy() && subagents.reports_by.is_none());
    }

    #[test]
    fn forgetting_them_says_whether_any_ran_and_drops_the_deadlines_and_reports() {
        let mut subagents = Subagents {
            stop_by: Some(tokio::time::Instant::now()),
            ..Subagents::default()
        };
        subagents.report_due(false);

        assert!(!subagents.clear());
        assert!(!subagents.is_busy());
        assert!(subagents.called("toolu_a", Some("toolu_outer"), None));
        assert!(subagents.clear());
        assert!(subagents.stop_by.is_none() && subagents.reports_by.is_none());
    }
}
