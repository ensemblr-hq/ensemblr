//! What this Machine keeps about Project automations (ADR 0250), in the
//! store's local tables, which never sync: which automations the user turned
//! on and the fingerprint of the command they approved, when each last fired,
//! and each run's record.
//!
//! The last-fired time and the run record that fired it are written in one
//! transaction ([`record_run`]), as ADR 0021 does for schedules, so a crash
//! can't leave a run without its firing or a firing without its run.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_core::automation::declaration::repository_fingerprint;
use ensemblr_core::automation::interval::Cause;
use ensemblr_core::automation::state::{Approval, Fingerprint};
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use ensemblr_protocol::{AutomationRunView, PickupNotice, RunOutcome};
use rusqlite::{Connection, OptionalExtension as _, Row, params};

use crate::store::{Store, StoreError};

mod open_runs;

pub(crate) use open_runs::{cancel_stale, disable_all, unfinished};

/// The tables, appended to the store's migrations: what is on and approved
/// (and whether a fetch saw the approved command change), when each
/// automation last fired and whether its runs are failing, every retained run,
/// and the settings the automation checkout last verified, so a restart knows
/// the declarations without reading a working tree a run may have edited.
pub(crate) const MIGRATION: &str = r"
CREATE TABLE automation_enabled (
    project TEXT NOT NULL,
    automation TEXT NOT NULL,
    fingerprint BLOB NOT NULL,
    enabled_at INTEGER NOT NULL,
    invalidated INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project, automation)
) STRICT;

CREATE TABLE automation_state (
    project TEXT NOT NULL,
    automation TEXT NOT NULL,
    last_fired_at INTEGER NOT NULL,
    failing INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (project, automation)
) STRICT;

CREATE TABLE automation_runs (
    id TEXT PRIMARY KEY,
    project TEXT NOT NULL,
    automation TEXT NOT NULL,
    cause TEXT NOT NULL,
    outcome TEXT NOT NULL,
    queued_at INTEGER NOT NULL,
    started_at INTEGER,
    ended_at INTEGER,
    exit_code INTEGER,
    reason TEXT
) STRICT;

CREATE INDEX automation_runs_by_automation
    ON automation_runs (project, automation, queued_at, id);

CREATE TABLE automation_checkout (
    project TEXT PRIMARY KEY,
    revision TEXT NOT NULL,
    settings TEXT NOT NULL
) STRICT;
";

/// How many runs of one automation the store retains, records and logs.
pub(crate) const KEEP_RUNS: usize = 50;

/// The reason a run gets when the daemon stopped while it was queued or
/// running.
pub(crate) const STOPPED_REASON: &str = "daemon stopped";

/// The columns of one run, in the order [`raw_run`] reads them.
const RUN_COLUMNS: &str =
    "id, automation, cause, outcome, queued_at, started_at, ended_at, exit_code, reason";

/// A run row as SQLite holds it, before its text columns are parsed.
struct RawRun {
    id: String,
    automation: String,
    cause: String,
    outcome: String,
    queued_at: i64,
    started_at: Option<i64>,
    ended_at: Option<i64>,
    exit_code: Option<i32>,
    reason: Option<String>,
}

/// Reads one run row laid out as [`RUN_COLUMNS`].
fn raw_run(row: &Row<'_>) -> rusqlite::Result<RawRun> {
    Ok(RawRun {
        id: row.get(0)?,
        automation: row.get(1)?,
        cause: row.get(2)?,
        outcome: row.get(3)?,
        queued_at: row.get(4)?,
        started_at: row.get(5)?,
        ended_at: row.get(6)?,
        exit_code: row.get(7)?,
        reason: row.get(8)?,
    })
}

/// A stored text that doesn't parse.
fn corrupt(what: &str, text: &str) -> StoreError {
    StoreError::Encode(format!("an automation run's {what} {text:?} is unknown"))
}

/// The text a [`Cause`] is stored as.
const fn cause_text(cause: Cause) -> &'static str {
    match cause {
        Cause::Interval => "interval",
        Cause::CatchUp => "catch-up",
        Cause::RunNow => "run-now",
    }
}

/// The cause `text` spells.
fn cause_of(text: &str) -> Result<Cause, StoreError> {
    match text {
        "interval" => Ok(Cause::Interval),
        "catch-up" => Ok(Cause::CatchUp),
        "run-now" => Ok(Cause::RunNow),
        other => Err(corrupt("cause", other)),
    }
}

/// The text a [`RunOutcome`] is stored as.
const fn outcome_text(outcome: RunOutcome) -> &'static str {
    match outcome {
        RunOutcome::Queued => "queued",
        RunOutcome::Running => "running",
        RunOutcome::Succeeded => "succeeded",
        RunOutcome::Failed => "failed",
        RunOutcome::TimedOut => "timed_out",
        RunOutcome::Cancelled => "cancelled",
        RunOutcome::FetchFailed => "fetch_failed",
    }
}

/// The outcome `text` spells.
fn outcome_of(text: &str) -> Result<RunOutcome, StoreError> {
    match text {
        "queued" => Ok(RunOutcome::Queued),
        "running" => Ok(RunOutcome::Running),
        "succeeded" => Ok(RunOutcome::Succeeded),
        "failed" => Ok(RunOutcome::Failed),
        "timed_out" => Ok(RunOutcome::TimedOut),
        "cancelled" => Ok(RunOutcome::Cancelled),
        "fetch_failed" => Ok(RunOutcome::FetchFailed),
        other => Err(corrupt("outcome", other)),
    }
}

/// The name `text` spells.
fn name_of(text: &str) -> Result<AutomationName, StoreError> {
    AutomationName::new(text).map_err(|_| corrupt("automation", text))
}

/// The run a [`RawRun`] holds.
fn view_of(raw: RawRun) -> Result<AutomationRunView, StoreError> {
    Ok(AutomationRunView {
        id: raw.id.parse().map_err(|_| corrupt("id", &raw.id))?,
        automation: name_of(&raw.automation)?,
        cause: cause_of(&raw.cause)?,
        outcome: outcome_of(&raw.outcome)?,
        queued_at: raw.queued_at,
        started_at: raw.started_at,
        ended_at: raw.ended_at,
        exit_code: raw.exit_code,
        reason: raw.reason,
        pickup: None,
    })
}

/// Reads every run `sql` selects with `parameters`, in the order it gives.
fn runs_where(
    connection: &Connection,
    sql: &str,
    parameters: impl rusqlite::Params,
) -> Result<Vec<AutomationRunView>, StoreError> {
    let mut query = connection.prepare_cached(sql)?;
    let rows = query.query_map(parameters, raw_run)?;
    rows.map(|row| view_of(row?)).collect()
}

/// Turns `automation` on with the approved `fingerprint`, and moves when it
/// last fired to `enabled_at`, so its first firing is one `every` after it.
/// Whether its runs are failing stays as it was: only a run that succeeds
/// clears it.
///
/// # Arguments
///
/// * `store` - the store to write.
/// * `project` - the Project the automation belongs to.
/// * `automation` - the automation to turn on.
/// * `fingerprint` - of what the user was shown.
/// * `repository` - for a pickup, the repository its forge issues come from,
///   `None` when none is read; a command keeps none.
/// * `enabled_at` - when they turned it on, in milliseconds since the Unix
///   epoch.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
pub(crate) fn enable(
    store: &mut Store,
    project: ProjectId,
    automation: AutomationName,
    fingerprint: Fingerprint,
    repository: Option<&str>,
    enabled_at: i64,
) -> Result<(), StoreError> {
    store.local(|sql| {
        sql.execute(
            "INSERT INTO automation_enabled (project, automation, fingerprint, enabled_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (project, automation)
             DO UPDATE SET fingerprint = ?3, enabled_at = ?4, invalidated = 0",
            params![
                project.to_string(),
                automation.as_str(),
                &fingerprint.action[..],
                enabled_at
            ],
        )?;
        sql.execute(
            "DELETE FROM automation_approved_links WHERE project = ?1 AND automation = ?2",
            params![project.to_string(), automation.as_str()],
        )?;
        if let Some(links) = fingerprint.links {
            sql.execute(
                "INSERT INTO automation_approved_links (project, automation, fingerprint)
                 VALUES (?1, ?2, ?3)",
                params![project.to_string(), automation.as_str(), &links[..]],
            )?;
        }
        sql.execute(
            "DELETE FROM automation_approved_repository WHERE project = ?1 AND automation = ?2",
            params![project.to_string(), automation.as_str()],
        )?;
        if fingerprint.links.is_some() {
            sql.execute(
                "INSERT INTO automation_approved_repository (project, automation, repository)
                 VALUES (?1, ?2, ?3)",
                params![project.to_string(), automation.as_str(), repository],
            )?;
        }
        sql.execute(
            "UPDATE automation_state SET last_fired_at = ?3 WHERE project = ?1 AND automation = ?2",
            params![project.to_string(), automation.as_str(), enabled_at],
        )?;
        Ok(())
    })
}

/// Turns `automation` off. Its runs stay, and so does whether they are
/// failing: only a run that succeeds clears that, so turning it off and on
/// again doesn't. Its last-fired time stays too, but nothing shows it while it
/// is off, and turning it on again moves it.
///
/// # Arguments
///
/// * `store` - the store to write.
/// * `project` - the Project.
/// * `automation` - the automation to turn off.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
pub(crate) fn disable(
    store: &mut Store,
    project: ProjectId,
    automation: AutomationName,
) -> Result<(), StoreError> {
    store.local(|sql| {
        sql.execute(
            "DELETE FROM automation_enabled WHERE project = ?1 AND automation = ?2",
            params![project.to_string(), automation.as_str()],
        )?;
        Ok(())
    })
}

/// The automations of `project` the user turned on.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or a row is corrupt.
pub(crate) fn enabled(
    store: &Store,
    project: ProjectId,
) -> Result<BTreeMap<AutomationName, Approval>, StoreError> {
    store.read(|connection| {
        let mut query = connection.prepare_cached(
            "SELECT automation, approved.fingerprint, enabled_at, invalidated, links.fingerprint,
                    named.automation IS NOT NULL, named.repository, named.moved
             FROM automation_enabled AS approved
             LEFT JOIN automation_approved_links AS links USING (project, automation)
             LEFT JOIN automation_approved_repository AS named USING (project, automation)
             WHERE project = ?1",
        )?;
        let rows = query.query_map(params![project.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Vec<u8>>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, bool>(3)?,
                row.get::<_, Option<Vec<u8>>>(4)?,
                row.get::<_, bool>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<bool>>(7)?,
            ))
        })?;
        let mut found = BTreeMap::new();
        for row in rows {
            let (name, action, enabled_at, invalidated, links, named, repository, moved) = row?;
            let print = |bytes: Vec<u8>| {
                <[u8; 32]>::try_from(bytes).map_err(|_| corrupt("fingerprint", &name))
            };
            let fingerprint = Fingerprint {
                action: print(action)?,
                links: links.map(print).transpose()?,
                repository: named.then(|| repository_fingerprint(repository.as_deref())),
            };
            found.insert(
                name_of(&name)?,
                Approval {
                    fingerprint,
                    enabled_at,
                    invalidated,
                    moved: moved == Some(true),
                },
            );
        }
        Ok(found)
    })
}

/// Turns off the approval of `automation` when it is for another repository
/// than `read`, the one its pickup is about to search, and keeps both names.
/// It stays off until turned on again (ADR 0280).
///
/// # Arguments
///
/// * `store` - the store to write.
/// * `project` - the Project.
/// * `automation` - the pickup.
/// * `read` - the repository it would read, `None` for none.
///
/// # Returns
///
/// The notice naming both when the approved repository is another one, `None`
/// when it is the same or nothing is approved.
///
/// # Errors
///
/// A [`StoreError`] when the transaction fails.
pub(crate) fn turn_off_if_moved(
    store: &mut Store,
    project: ProjectId,
    automation: AutomationName,
    read: Option<&str>,
) -> Result<Option<PickupNotice>, StoreError> {
    let ids = params![project.to_string(), automation.as_str()];
    store.local(|sql| {
        let kept = sql
            .query_row(
                "SELECT repository FROM automation_approved_repository
                 WHERE project = ?1 AND automation = ?2",
                ids,
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?;
        let Some(approved) = kept.filter(|approved| approved.as_deref() != read) else {
            return Ok(None);
        };
        sql.execute(
            "UPDATE automation_approved_repository SET moved = 1, found = ?3
             WHERE project = ?1 AND automation = ?2",
            params![project.to_string(), automation.as_str(), read],
        )?;
        sql.execute(
            "UPDATE automation_enabled SET invalidated = 1
             WHERE project = ?1 AND automation = ?2",
            ids,
        )?;
        let now = read.map(str::to_owned);
        Ok(Some(PickupNotice::RepositoryChanged { approved, now }))
    })
}

/// The notice naming the repository `automation` was turned on for and the other
/// one a run found, while it is off for that.
///
/// # Errors
///
/// A [`StoreError`] when the read fails.
pub(crate) fn moved_notice(
    store: &Store,
    project: ProjectId,
    automation: AutomationName,
) -> Result<Option<PickupNotice>, StoreError> {
    store.read(|connection| {
        Ok(connection
            .query_row(
                "SELECT repository, found FROM automation_approved_repository
                 JOIN automation_enabled USING (project, automation)
                 WHERE project = ?1 AND automation = ?2 AND moved = 1",
                params![project.to_string(), automation.as_str()],
                |row| {
                    Ok(PickupNotice::RepositoryChanged {
                        approved: row.get(0)?,
                        now: row.get(1)?,
                    })
                },
            )
            .optional()?)
    })
}

/// The automations of `project` whose runs are failing: a run failed, or
/// its fetch did, and none has succeeded since.
///
/// # Arguments
///
/// * `store` - the store to read.
/// * `project` - the Project.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or a row is corrupt.
pub(crate) fn failing(
    store: &Store,
    project: ProjectId,
) -> Result<BTreeSet<AutomationName>, StoreError> {
    store.read(|connection| {
        let mut query = connection.prepare_cached(
            "SELECT automation FROM automation_state WHERE project = ?1 AND failing = 1",
        )?;
        let rows = query.query_map(params![project.to_string()], |row| row.get::<_, String>(0))?;
        rows.map(|row| name_of(&row?)).collect()
    })
}

/// Keeps what the automation checkout verified and, in the same transaction,
/// marks every approval whose command that settings file no longer declares
/// as invalidated: either both are in the store or neither is, so a crash
/// can't leave the new settings beside an approval of a command they dropped.
///
/// # Arguments
///
/// * `store` - the store to write.
/// * `project` - the Project.
/// * `revision` - the commit the checkout was at.
/// * `settings` - the settings file's text at that commit.
/// * `invalidate` - the automations whose approved command changed.
///
/// # Errors
///
/// A [`StoreError`] when the transaction fails; nothing is written then.
pub(crate) fn put_checkout(
    store: &mut Store,
    project: ProjectId,
    revision: &str,
    settings: &str,
    invalidate: &[AutomationName],
) -> Result<(), StoreError> {
    store.local(|sql| {
        sql.execute(
            "INSERT INTO automation_checkout (project, revision, settings) VALUES (?1, ?2, ?3)
             ON CONFLICT (project) DO UPDATE SET revision = ?2, settings = ?3",
            params![project.to_string(), revision, settings],
        )?;
        for automation in invalidate {
            sql.execute(
                "UPDATE automation_enabled SET invalidated = 1
                 WHERE project = ?1 AND automation = ?2",
                params![project.to_string(), automation.as_str()],
            )?;
        }
        Ok(())
    })
}

/// The revision and the settings text the checkout last verified, if it
/// ever was fetched.
///
/// # Arguments
///
/// * `store` - the store to read.
/// * `project` - the Project.
///
/// # Errors
///
/// A [`StoreError`] when the read fails.
pub(crate) fn checkout(
    store: &Store,
    project: ProjectId,
) -> Result<Option<(String, String)>, StoreError> {
    store.read(|connection| {
        Ok(connection
            .query_row(
                "SELECT revision, settings FROM automation_checkout WHERE project = ?1",
                params![project.to_string()],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?)
    })
}

/// The Projects with at least one automation turned on whose approval stands,
/// by id: an approval a fetch invalidated gives the engine nothing to run.
///
/// # Arguments
///
/// * `store` - the store to read.
///
/// # Returns
///
/// The Projects' ids, in order.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or a row is corrupt.
pub(crate) fn enabled_projects(store: &Store) -> Result<Vec<ProjectId>, StoreError> {
    store.read(|connection| {
        let mut query = connection.prepare_cached(
            "SELECT DISTINCT project FROM automation_enabled WHERE invalidated = 0
                 ORDER BY project",
        )?;
        let rows = query.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|row| {
            let text = row?;
            text.parse().map_err(|_| corrupt("project", &text))
        })
        .collect()
    })
}

/// When each automation of `project` last fired.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or a row is corrupt.
pub(crate) fn last_fired(
    store: &Store,
    project: ProjectId,
) -> Result<BTreeMap<AutomationName, i64>, StoreError> {
    store.read(|connection| {
        let mut query = connection.prepare_cached(
            "SELECT automation, last_fired_at FROM automation_state WHERE project = ?1",
        )?;
        let rows = query.query_map(params![project.to_string()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        let mut found = BTreeMap::new();
        for row in rows {
            let (name, at) = row?;
            found.insert(name_of(&name)?, at);
        }
        Ok(found)
    })
}

/// Moves `automation`'s last-fired time to `at`, with no run: a skipped tick
/// is consumed, and a clock that went back moves it back.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
pub(crate) fn set_last_fired(
    store: &mut Store,
    project: ProjectId,
    automation: AutomationName,
    at: i64,
) -> Result<(), StoreError> {
    store.local(|sql| upsert_last_fired(sql, project, automation, at))
}

/// Writes `automation`'s last-fired time.
fn upsert_last_fired(
    connection: &Connection,
    project: ProjectId,
    automation: AutomationName,
    at: i64,
) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO automation_state (project, automation, last_fired_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (project, automation) DO UPDATE SET last_fired_at = ?3",
        params![project.to_string(), automation.as_str(), at],
    )?;
    Ok(())
}

/// Records `run` of `project` and moves its automation's last-fired time to
/// `fired_at`, in one transaction, then deletes the automation's runs past
/// the newest [`KEEP_RUNS`] in the same one.
///
/// If the run can't be written, the last-fired time stays where it was.
///
/// # Returns
///
/// The ids of the runs the retention deleted, whose log files the caller
/// removes once the transaction is in.
///
/// # Errors
///
/// A [`StoreError`] when the transaction fails; nothing is written then.
pub(crate) fn record_run(
    store: &mut Store,
    project: ProjectId,
    run: &AutomationRunView,
    fired_at: i64,
    repository: Option<&str>,
) -> Result<Vec<AutomationRunId>, StoreError> {
    store.local(|sql| {
        super::charge::charge(sql, project, repository)?;
        sql.execute(
            "INSERT INTO automation_runs
                 (id, project, automation, cause, outcome, queued_at, started_at, ended_at,
                  exit_code, reason)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                run.id.to_string(),
                project.to_string(),
                run.automation.as_str(),
                cause_text(run.cause),
                outcome_text(run.outcome),
                run.queued_at,
                run.started_at,
                run.ended_at,
                run.exit_code,
                run.reason,
            ],
        )?;
        upsert_last_fired(sql, project, run.automation, fired_at)?;
        if let Some(report) = &run.pickup {
            super::pickup::report::insert(sql, project, run.id, report)?;
        }
        if run.outcome == RunOutcome::FetchFailed {
            sql.execute(
                "UPDATE automation_state SET failing = 1 WHERE project = ?1 AND automation = ?2",
                params![project.to_string(), run.automation.as_str()],
            )?;
        }
        prune(sql, project, run.automation)
    })
}

/// Deletes `automation`'s runs but the newest [`KEEP_RUNS`], newest by the
/// order they were recorded in, never by their clock; a queued or running
/// run is never deleted, whatever its place. A record with no run goes too.
///
/// # Arguments
///
/// * `connection` - the connection of the open transaction.
/// * `project` - the Project.
/// * `automation` - the automation whose old runs go.
///
/// # Returns
///
/// The ids deleted.
///
/// # Errors
///
/// A [`StoreError`] when the delete fails or a row's id is corrupt.
fn prune(
    connection: &Connection,
    project: ProjectId,
    automation: AutomationName,
) -> Result<Vec<AutomationRunId>, StoreError> {
    let mut query = connection.prepare_cached(
        "DELETE FROM automation_runs
         WHERE id IN (
             SELECT id FROM automation_runs
             WHERE project = ?1 AND automation = ?2
             ORDER BY rowid DESC
             LIMIT -1 OFFSET ?3)
           AND outcome NOT IN ('queued', 'running')
         RETURNING id",
    )?;
    let rows = query.query_map(
        params![
            project.to_string(),
            automation.as_str(),
            i64::try_from(KEEP_RUNS).unwrap_or(i64::MAX)
        ],
        |row| row.get::<_, String>(0),
    )?;
    let pruned = rows
        .map(|row| {
            let text = row?;
            text.parse().map_err(|_| corrupt("id", &text))
        })
        .collect::<Result<Vec<_>, _>>()?;
    connection.execute(
        "DELETE FROM automation_pickup_runs WHERE run NOT IN (SELECT id FROM automation_runs)",
        [],
    )?;
    Ok(pruned)
}

/// What a run came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ended {
    /// How it ended.
    pub(crate) outcome: RunOutcome,
    /// When its command started.
    pub(crate) started_at: Option<i64>,
    pub(crate) finished_at: i64,
    pub(crate) exit_code: Option<i32>,
    /// Why it didn't finish, if it didn't.
    pub(crate) reason: Option<String>,
}

/// Writes how `run` ended, and whether its automation is failing: a run that
/// succeeded clears it, one that failed, timed out or whose fetch failed sets
/// it, and one that was cancelled leaves it as it was.
///
/// # Arguments
///
/// * `store` - the store to write.
/// * `run` - the run that ended.
/// * `ended` - how it ended.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
pub(crate) fn finish_run(
    store: &mut Store,
    run: AutomationRunId,
    ended: &Ended,
) -> Result<(), StoreError> {
    store.local(|sql| {
        sql.execute(
            "UPDATE automation_runs
             SET outcome = ?2, started_at = COALESCE(?3, started_at), ended_at = ?4,
                 exit_code = ?5, reason = ?6
             WHERE id = ?1",
            params![
                run.to_string(),
                outcome_text(ended.outcome),
                ended.started_at,
                ended.finished_at,
                ended.exit_code,
                ended.reason,
            ],
        )?;
        let failing = match ended.outcome {
            RunOutcome::Succeeded => Some(false),
            RunOutcome::Failed | RunOutcome::TimedOut | RunOutcome::FetchFailed => Some(true),
            RunOutcome::Queued | RunOutcome::Running | RunOutcome::Cancelled => None,
        };
        if let Some(failing) = failing {
            sql.execute(
                "INSERT INTO automation_state (project, automation, last_fired_at, failing)
                 SELECT project, automation, queued_at, ?2 FROM automation_runs WHERE id = ?1
                 ON CONFLICT (project, automation) DO UPDATE SET failing = ?2",
                params![run.to_string(), failing],
            )?;
        }
        Ok(())
    })
}

/// Marks a queued run as running, once its job has a slot.
///
/// # Errors
///
/// A [`StoreError`] when the write fails.
pub(crate) fn mark_running(
    store: &mut Store,
    run: AutomationRunId,
    started_at: i64,
) -> Result<(), StoreError> {
    store.local(|sql| {
        sql.execute(
            "UPDATE automation_runs SET outcome = 'running', started_at = ?2
             WHERE id = ?1 AND outcome = 'queued'",
            params![run.to_string(), started_at],
        )?;
        Ok(())
    })
}

/// The newest run of each automation of `project` that has one, newest by
/// the order the runs were recorded in.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or a row is corrupt.
pub(crate) fn latest(
    store: &Store,
    project: ProjectId,
) -> Result<BTreeMap<AutomationName, AutomationRunView>, StoreError> {
    store.read(|connection| {
        let sql = format!(
            "SELECT {RUN_COLUMNS} FROM automation_runs AS newest
             WHERE project = ?1 AND NOT EXISTS (
                 SELECT 1 FROM automation_runs AS later
                 WHERE later.project = newest.project AND later.automation = newest.automation
                   AND later.rowid > newest.rowid)"
        );
        let runs = runs_where(connection, &sql, params![project.to_string()])?;
        Ok(runs.into_iter().map(|run| (run.automation, run)).collect())
    })
}

/// One retained run page and its optional continuation cursor.
pub(crate) type RunsPage = (Vec<AutomationRunView>, Option<AutomationRunId>);

/// Reads up to twenty runs of `project`'s `automation`, strictly before `before` in insertion order. Returns no page for a foreign,
/// pruned or mismatched cursor, otherwise the records and continuation id.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or a row is corrupt.
pub(crate) fn runs_before(
    store: &Store,
    project: ProjectId,
    automation: AutomationName,
    before: Option<AutomationRunId>,
) -> Result<Option<RunsPage>, StoreError> {
    store.read(|connection| {
        let name = automation.as_str();
        let cursor: Option<i64> = match before {
            Some(id) => connection
                .query_row(
                    "SELECT rowid FROM automation_runs WHERE project = ?1 AND id = ?2
                 AND automation = ?3",
                    params![project.to_string(), id.to_string(), name],
                    |row| row.get(0),
                )
                .optional()?,
            None => None,
        };
        if before.is_some() && cursor.is_none() {
            return Ok(None);
        }
        let sql = format!(
            "SELECT {RUN_COLUMNS} FROM automation_runs
            WHERE project = ?1 AND automation = ?2
            AND (?3 IS NULL OR rowid < ?3) ORDER BY rowid DESC LIMIT 21"
        );
        let mut runs = runs_where(connection, &sql, params![project.to_string(), name, cursor])?;
        let more = runs.len() > 20;
        runs.truncate(20);
        let next = if more {
            runs.last().map(|run| run.id)
        } else {
            None
        };
        Ok(Some((runs, next)))
    })
}

/// One run of `automation`: the named one, or the newest.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or the row is corrupt.
pub(crate) fn run(
    store: &Store,
    project: ProjectId,
    automation: AutomationName,
    id: Option<AutomationRunId>,
) -> Result<Option<AutomationRunView>, StoreError> {
    store.read(|connection| {
        let sql = format!(
            "SELECT {RUN_COLUMNS} FROM automation_runs
             WHERE project = ?1 AND automation = ?2 AND (?3 IS NULL OR id = ?3)
             ORDER BY rowid DESC LIMIT 1"
        );
        let runs = runs_where(
            connection,
            &sql,
            params![
                project.to_string(),
                automation.as_str(),
                id.map(|id| id.to_string())
            ],
        )?;
        Ok(runs.into_iter().next())
    })
}

/// The automation whose run is queued or running for `project`, with the
/// run: the one that holds the Project. A run whose command an earlier daemon
/// left, and which nothing could tell is gone, holds it too.
///
/// # Errors
///
/// A [`StoreError`] when the read fails or the row is corrupt.
pub(crate) fn active(
    store: &Store,
    project: ProjectId,
) -> Result<Option<(AutomationName, AutomationRunId)>, StoreError> {
    store.read(|connection| {
        let found = connection
            .query_row(
                "SELECT automation, id FROM automation_runs
                 WHERE project = ?1 AND (outcome IN ('queued', 'running')
                     OR id IN (SELECT run FROM automation_groups
                               JOIN process_groups USING (grp, started)))
                 ORDER BY rowid LIMIT 1",
                params![project.to_string()],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;
        found
            .map(|(name, id)| Ok((name_of(&name)?, id.parse().map_err(|_| corrupt("id", &id))?)))
            .transpose()
    })
}

/// Deletes everything the store holds about `project`: what is on, when each
/// last fired and every run. Its checkout and logs are the caller's.
///
/// # Errors
///
/// A [`StoreError`] when the transaction fails; nothing is deleted then.
pub(crate) fn drop_project(store: &mut Store, project: ProjectId) -> Result<(), StoreError> {
    store.local(|sql| {
        for table in [
            "automation_enabled",
            "automation_approved_links",
            "automation_approved_repository",
            "automation_state",
            "automation_runs",
            "automation_checkout",
            "automation_pickup_runs",
        ] {
            sql.execute(
                &format!("DELETE FROM {table} WHERE project = ?1"),
                params![project.to_string()],
            )?;
        }
        Ok(())
    })
}
