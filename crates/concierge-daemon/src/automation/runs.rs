//! Runs as clients see them.

use concierge_core::{RunCause, RunOutcome, TaskId, TriggerKind};
use concierge_protocol::{
    Failure, RunCause as CauseInfo, RunInfo, RunOutcome as OutcomeInfo, RunState,
};
use concierge_store::{RunSummary, StoreError};

use crate::registry::{Registry, internal};

impl Registry {
    /// `summaries` as clients see them: each Run with its Task's title and
    /// what the Task is doing now.
    pub(super) async fn run_infos(
        &self,
        summaries: Vec<RunSummary>,
    ) -> Result<Vec<RunInfo>, Failure> {
        // A deleted Task has no title to look up.
        let tasks: Vec<Option<TaskId>> = summaries
            .iter()
            .map(|summary| (!summary.task_deleted).then(|| summary.run.task()))
            .collect();
        let titles = self
            .shared
            .store
            .read(move |reader| {
                tasks
                    .into_iter()
                    .map(|task| {
                        let Some(task) = task else {
                            return Ok(None);
                        };
                        Ok(reader
                            .task(task)?
                            .and_then(|summary| summary.title)
                            .map(|title| title.to_string()))
                    })
                    .collect::<Result<Vec<_>, StoreError>>()
            })
            .await
            .map_err(|error| internal(&error))?;
        Ok(summaries
            .into_iter()
            .zip(titles)
            .map(|(summary, title)| {
                let status = self.shared.status(summary.run.task());
                let outcome = summary.outcome.map(outcome_info);
                RunInfo {
                    id: summary.run.id(),
                    automation: summary.run.automation(),
                    task: summary.run.task(),
                    cause: cause_info(summary.run.cause()),
                    started: summary.started.wall_millis(),
                    title,
                    task_deleted: summary.task_deleted,
                    state: RunState::resolve(outcome, &status, summary.task_deleted),
                    status,
                    outcome,
                }
            })
            .collect())
    }
}

fn cause_info(cause: RunCause) -> CauseInfo {
    match cause {
        RunCause::RunNow => CauseInfo::RunNow,
        RunCause::Trigger(TriggerKind::Schedule) => CauseInfo::Schedule,
        RunCause::Trigger(TriggerKind::WatchedFolder) => CauseInfo::WatchedFolder,
        RunCause::Trigger(TriggerKind::LocalWebhook) => CauseInfo::LocalWebhook,
        RunCause::Trigger(TriggerKind::LoginOrWake) => CauseInfo::LoginOrWake,
        RunCause::Trigger(TriggerKind::TerminalCommand) => CauseInfo::TerminalCommand,
    }
}

const fn outcome_info(outcome: RunOutcome) -> OutcomeInfo {
    match outcome {
        RunOutcome::Completed => OutcomeInfo::Completed,
        RunOutcome::Failed => OutcomeInfo::Failed,
        RunOutcome::Interrupted => OutcomeInfo::Interrupted,
    }
}
