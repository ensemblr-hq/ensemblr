//! Runs that nothing recorded the end of.

use concierge_core::RunOutcome;
use concierge_event::AutomationEvent;
use concierge_store::{Store, StoreError};

/// Marks every Run this Machine started and nothing ended as interrupted.
///
/// It runs before any Task's actor does, when the store opens: a Run left
/// without an outcome belongs to a daemon that stopped while its Task was
/// at work, and no Task runs now. A Run that ended already keeps its
/// outcome, because the first end of a Run is its outcome. A Run another
/// Machine started stays open: its Task may be at work there (phase 18).
pub(crate) fn recover_runs(store: &mut Store) -> Result<(), StoreError> {
    // Every stream is this Machine's: a Run started under any of them
    // (ADR 0097).
    let reader = store.reader()?;
    let mut unfinished = Vec::new();
    for (stream, _) in store.streams() {
        unfinished.extend(reader.unfinished_runs(stream)?);
    }
    if unfinished.is_empty() {
        return Ok(());
    }
    let count = unfinished.len();
    store.append_all(unfinished.into_iter().map(|run| {
        AutomationEvent::RunEnded {
            run: run.id(),
            outcome: RunOutcome::Interrupted,
        }
        .into()
    }))?;
    tracing::info!(
        count,
        "marked Runs the last daemon left unfinished as interrupted"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use concierge_core::{
        Access, AccessLevel, ApprovalMode, Automation, AutomationId, Harness, Name, RunId, RunIds,
        RunMachines, SessionId, TaskDefinition, TaskId, Trigger,
    };
    use concierge_event::{Event, TaskEvent};
    use uuid::Uuid;

    use super::*;

    fn start_run(store: &mut Store, automation: &Automation, n: u128) -> RunId {
        let ids = RunIds {
            run: RunId::from_uuid(Uuid::from_u128(n)),
            task: TaskId::from_uuid(Uuid::from_u128(n + 100)),
            session: SessionId::from_uuid(Uuid::from_u128(n + 200)),
            harness: Harness::ClaudeCode,
        };
        let (run, task) = automation.fire(store.machine(), ids).unwrap();
        store
            .append_all([
                Event::Task(TaskEvent::Created(task)),
                AutomationEvent::RunStarted(run).into(),
            ])
            .unwrap();
        run.id()
    }

    fn outcomes(store: &Store, automation: &Automation) -> Vec<(RunId, Option<RunOutcome>)> {
        let mut history = store
            .reader()
            .unwrap()
            .run_history(automation.id(), 10)
            .unwrap();
        history.sort_by_key(|summary| summary.run.id().to_string());
        history
            .iter()
            .map(|summary| (summary.run.id(), summary.outcome))
            .collect()
    }

    #[test]
    fn runs_without_an_outcome_are_marked_interrupted_and_the_rest_keep_theirs() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(directory.path().join("concierge.db")).unwrap();
        let definition = TaskDefinition::new(
            "Say hello",
            Access::new(AccessLevel::FullAccess),
            ApprovalMode::Auto,
        )
        .unwrap();
        let automation = Automation::new(
            AutomationId::from_uuid(Uuid::from_u128(1)),
            Name::new("Hello").unwrap(),
            definition,
            Trigger::LoginOrWake,
            RunMachines::one(store.machine()),
        );
        let orphan = start_run(&mut store, &automation, 10);
        let done = start_run(&mut store, &automation, 11);
        store
            .append(
                AutomationEvent::RunEnded {
                    run: done,
                    outcome: RunOutcome::Completed,
                }
                .into(),
            )
            .unwrap();

        recover_runs(&mut store).unwrap();

        assert_eq!(
            outcomes(&store, &automation),
            [
                (orphan, Some(RunOutcome::Interrupted)),
                (done, Some(RunOutcome::Completed)),
            ]
        );
    }
}
