//! What a pickup run did, kept beside its record in `automation_pickup_runs`,
//! and how the runs a stopped daemon left are settled. A report names an issue
//! by its identifier and page, never its title.

use ensemblr_core::{AutomationName, AutomationRunId, ProjectId, WorkspaceId};
use ensemblr_protocol::{
    AutomationRunView, LeftOut, LeftOutReason, PickedUp, PickedUpState, PickupIssue, PickupReport,
    RunOutcome, StartProblem,
};
use rusqlite::{Connection, OptionalExtension as _, params};

use super::super::store::{self, Ended, STOPPED_REASON};
use crate::shared::Shared;
use crate::state::State;
use crate::store::{Store, StoreError};

/// The most issues a report lists as left out; the rest are only counted.
const LEFT_OUT: usize = 50;

/// The report of a run that has done nothing yet, for the ready marker
/// `marker`.
pub(in crate::automation) fn empty(marker: &str) -> PickupReport {
    PickupReport {
        marker: marker.to_owned(),
        started: Vec::new(),
        left_out: Vec::new(),
        more_left_out: 0,
        notices: Vec::new(),
    }
}

/// Adds `issue`, left out for `reason`, to `report`.
pub(super) fn leave_out(report: &mut PickupReport, issue: PickupIssue, reason: LeftOutReason) {
    if report.left_out.len() < LEFT_OUT {
        report.left_out.push(LeftOut { issue, reason });
    } else {
        report.more_left_out = report.more_left_out.saturating_add(1);
    }
}

/// `report` as the store keeps it.
///
/// # Errors
///
/// [`StoreError::Encode`] when it doesn't encode.
fn encoded(report: &PickupReport) -> Result<String, StoreError> {
    serde_json::to_string(report).map_err(|error| StoreError::Encode(error.to_string()))
}

/// The report `text` holds; one that doesn't parse is logged and is absent,
/// so it never fails a list.
fn decoded(text: &str) -> Option<PickupReport> {
    serde_json::from_str(text)
        .map_err(|error| tracing::warn!(%error, "couldn't read a pickup run's report"))
        .ok()
}

/// Writes the first report of `run`, inside the transaction that records it.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
pub(in crate::automation) fn insert(
    connection: &Connection,
    project: ProjectId,
    run: AutomationRunId,
    report: &PickupReport,
) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO automation_pickup_runs (run, project, report) VALUES (?1, ?2, ?3)",
        params![run.to_string(), project.to_string(), encoded(report)?],
    )?;
    Ok(())
}

/// Replaces the report of `run`. A run whose Project was removed has none any
/// more, and gets none. A Workspace whose start it calls interrupted is marked
/// so for as long as it is here, since reports are pruned ([`interrupted`]),
/// and noted in `state`, which summaries read.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
pub(super) fn save(
    state: &State,
    store: &mut Store,
    run: AutomationRunId,
    report: &PickupReport,
) -> Result<(), StoreError> {
    let text = encoded(report)?;
    store.local(|sql| {
        sql.execute(
            "UPDATE automation_pickup_runs SET report = ?2 WHERE run = ?1",
            params![run.to_string(), text],
        )?;
        for workspace in interrupted_starts(report) {
            sql.execute(
                "INSERT OR IGNORE INTO automation_interrupted (workspace) VALUES (?1)",
                params![workspace.to_string()],
            )?;
        }
        Ok(())
    })?;
    for workspace in interrupted_starts(report) {
        state.note_interrupted(workspace);
    }
    Ok(())
}

/// The Workspaces whose start `report` calls interrupted.
fn interrupted_starts(report: &PickupReport) -> impl Iterator<Item = WorkspaceId> {
    let why = StartProblem::Interrupted;
    let not_started = PickedUpState::NotStarted { why };
    report
        .started
        .iter()
        .filter(move |picked| picked.state == not_started)
        .map(|picked| picked.workspace)
}

/// Publishes the Workspaces `report` calls interrupted, which hold no issue
/// from then on. Call it with neither the store's nor the records' lock held.
pub(super) fn publish_interrupted(shared: &Shared, report: &PickupReport) {
    for workspace in interrupted_starts(report) {
        crate::workspaces::publish(shared, workspace);
    }
}

/// The Workspaces whose start was interrupted before their Session was recorded
/// or sent its first message.
///
/// # Errors
///
/// A [`StoreError`] when the read fails. An id that doesn't parse is skipped.
pub(crate) fn interrupted(store: &Store) -> Result<Vec<WorkspaceId>, StoreError> {
    store.read(|connection| {
        let mut query = connection.prepare("SELECT workspace FROM automation_interrupted")?;
        let rows = query.query_map([], |row| row.get::<_, String>(0))?;
        rows.filter_map(|row| row.map(|id| id.parse().ok()).transpose())
            .map(|row| row.map_err(StoreError::from))
            .collect()
    })
}

/// Fills in the report of `run`, if it is a pickup's.
///
/// # Errors
///
/// A [`StoreError`] when the read fails.
pub(in crate::automation) fn attach(
    store: &Store,
    run: &mut AutomationRunView,
) -> Result<(), StoreError> {
    let text: Option<String> = store.read(|connection| {
        Ok(connection
            .query_row(
                "SELECT report FROM automation_pickup_runs WHERE run = ?1",
                params![run.id.to_string()],
                |row| row.get(0),
            )
            .optional()?)
    })?;
    run.pickup = text.as_deref().and_then(decoded);
    Ok(())
}

/// A report with the run it belongs to and that run's automation.
pub(super) struct Kept {
    /// The run.
    pub(super) run: AutomationRunId,
    /// The run's automation.
    pub(super) automation: AutomationName,
    /// Whether the run is still going.
    unfinished: bool,
    /// What it did.
    pub(super) report: PickupReport,
}

/// Every retained report, of `project` alone when it is named.
///
/// # Errors
///
/// A [`StoreError`] when the read fails. A row that doesn't parse is skipped.
pub(super) fn kept(store: &Store, project: Option<ProjectId>) -> Result<Vec<Kept>, StoreError> {
    store.read(|connection| {
        let mut query = connection.prepare_cached(
            "SELECT runs.id, runs.automation, runs.outcome, reports.report
             FROM automation_pickup_runs AS reports
             JOIN automation_runs AS runs ON runs.id = reports.run
             WHERE ?1 IS NULL OR reports.project = ?1
             ORDER BY runs.rowid",
        )?;
        let rows = query.query_map(params![project.map(|project| project.to_string())], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        let mut kept = Vec::new();
        for row in rows {
            let (run, automation, outcome, report) = row?;
            let (Ok(run), Ok(automation), Some(report)) = (
                run.parse(),
                AutomationName::new(&automation),
                decoded(&report),
            ) else {
                continue;
            };
            kept.push(Kept {
                run,
                automation,
                unfinished: matches!(outcome.as_str(), "queued" | "running"),
                report,
            });
        }
        Ok(kept)
    })
}

/// Settles the runs a stopped daemon left running, before they are cancelled:
/// every start it had begun is read from what exists now. A run that left an
/// issue with a Workspace and no working start ends `failed`, so its
/// automation shows as failing.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `now` - the time, in milliseconds since the Unix epoch.
pub(in crate::automation) fn recover(shared: &Shared, now: i64) {
    let left = match kept(&shared.state.store(), None) {
        Ok(left) => left,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the pickup runs a stopped daemon left");
            return;
        }
    };
    for run in left.into_iter().filter(|kept| kept.unfinished) {
        let report = settled(shared, &run.report);
        let failed = report
            .started
            .iter()
            .any(|picked| matches!(picked.state, PickedUpState::NotStarted { .. }));
        let ended = Ended {
            outcome: RunOutcome::Failed,
            started_at: None,
            finished_at: now,
            exit_code: None,
            reason: Some(STOPPED_REASON.to_owned()),
        };
        let mut store = shared.state.store();
        let mut written = save(&shared.state, &mut store, run.run, &report);
        if written.is_ok() && failed {
            written = store::finish_run(&mut store, run.run, &ended);
        }
        drop(store);
        if let Err(error) = written {
            tracing::warn!(%error, run = %run.run, "couldn't settle a pickup run");
        }
        publish_interrupted(shared, &report);
    }
}

/// `report` with every start that was under way settled: an issue whose
/// Workspace was never recorded is left out, one whose Session was never sent
/// its first message is not started, and any other is started.
fn settled(shared: &Shared, report: &PickupReport) -> PickupReport {
    let mut next = PickupReport {
        started: Vec::new(),
        ..report.clone()
    };
    for picked in &report.started {
        if picked.state != PickedUpState::Starting {
            next.started.push(picked.clone());
            continue;
        }
        let (made, recorded) = {
            let records = shared.state.records();
            (
                records.workspaces.contains_key(&picked.workspace),
                records.session(picked.session).is_some(),
            )
        };
        if !made {
            leave_out(&mut next, picked.issue.clone(), LeftOutReason::Interrupted);
            continue;
        }
        let sent = recorded && crate::sessions::timeline_end(shared, picked.session).seq > 0;
        let state = if sent {
            PickedUpState::Started
        } else {
            PickedUpState::NotStarted {
                why: StartProblem::Interrupted,
            }
        };
        next.started.push(PickedUp {
            state,
            ..picked.clone()
        });
    }
    next
}
