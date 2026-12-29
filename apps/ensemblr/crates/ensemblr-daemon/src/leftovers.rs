//! The process groups a dead daemon left running, and the next daemon's
//! sweep of them (ADR 0080, ADR 0203).
//!
//! Every Harness's process and every compute-queue job runs in a process
//! group of its own, so that stopping it also stops what it started. A
//! daemon that crashes or is killed stops none of them: an agent's dev
//! server or watcher keeps its port and its CPU. So the [`Ledger`] keeps one
//! row per running group in the store's `process_groups`, written when the
//! process starts and removed once it and its group are gone. At start,
//! before anything starts a group, [`sweep`] stops every group the rows
//! name, with the identity check Concierge's daemon uses
//! (`ensemblr_harness::leftovers`), and removes the rows.
//!
//! An automation's group is recorded for its run too, before its command runs
//! (ADR 0276). A row of one that a sweep can't settle counts as an open run,
//! for starting and for a stop's confirmation, and [`retry_automations`] tries
//! it again while the daemon runs. The release before recorded no runs, so a
//! row without one that a start finds may be a run's too: [`link_unknown`]
//! marks it, and it counts as an open run of every Project.

use std::sync::{Arc, Weak};

use ensemblr_core::AutomationRunId;
use ensemblr_harness::leftovers::{Graces, Probe, Record, Verdict, exists, stop_judged};
use ensemblr_harness::{GroupLedger, Registration};
use rusqlite::params;

use crate::shared::Shared;
use crate::store::StoreError;

/// The table of running groups, one row per group: its leader's pid, when
/// that leader started and which boot of the machine that was.
pub(crate) const MIGRATION: &str = r"
CREATE TABLE process_groups (
    grp INTEGER NOT NULL,
    started TEXT NOT NULL,
    boot TEXT NOT NULL,
    PRIMARY KEY (grp, started)
) STRICT;
";

/// The daemon's ledger of running process groups, kept in its store so the
/// next daemon can read it.
#[derive(Debug)]
pub(crate) struct Ledger {
    shared: Weak<Shared>,
}

/// The ledger the Harnesses' backends and the compute queue write to.
pub(crate) fn ledger(shared: &Arc<Shared>) -> Arc<dyn GroupLedger> {
    Arc::new(Ledger {
        shared: Arc::downgrade(shared),
    })
}

/// What `automation_groups` holds in place of a run for a group that an earlier
/// daemon left without one.
const UNKNOWN_RUN: &str = "";

/// Marks every recorded group that isn't linked to a run as one that may be a
/// run's. Call it as the store opens, before this daemon starts any group: then
/// every row is an earlier daemon's, and one that fails here fails the start,
/// so none is ever overlooked. The mark stays with the row until a sweep
/// settles it.
///
/// # Errors
///
/// SQLite's error when the rows can't be read or written.
pub(crate) fn link_unknown(sql: &rusqlite::Connection) -> rusqlite::Result<()> {
    sql.execute(
        "INSERT OR IGNORE INTO automation_groups (grp, started, run)
         SELECT grp, started, ?1 FROM process_groups",
        [UNKNOWN_RUN],
    )?;
    Ok(())
}

impl GroupLedger for Ledger {
    /// Records `group`, a Session's or an ordinary job's.
    ///
    /// # Returns
    ///
    /// What takes the record away when it is dropped.
    fn started(&self, group: u32) -> Registration {
        Registration::new(self.write(group, None))
    }
}

/// Records `group`, whose process waits to be told, as `run`'s.
///
/// # Returns
///
/// What takes the record away when it is dropped, or `None` when nothing was
/// recorded, and the process mustn't run its command.
pub(crate) fn record_run(
    shared: &Arc<Shared>,
    group: u32,
    run: AutomationRunId,
) -> Option<Registration> {
    let ledger = Ledger {
        shared: Arc::downgrade(shared),
    };
    ledger.write(group, Some(run)).map(Registration::new)
}

impl Ledger {
    /// Writes the row of `group`, with the `run` it is of when an automation
    /// started it and without one otherwise, and returns the entry that removes
    /// it. The row replaces an earlier boot's of the same group and start.
    /// `None` when there is nothing to write, or it can't be written, which
    /// is logged: a process that isn't on the ledger is a risk, not a reason
    /// to fail its Session or job.
    fn write(&self, group: u32, run: Option<AutomationRunId>) -> Option<Entry> {
        let Some(record) = Record::of(group) else {
            tracing::debug!(group, "a process group has no start time or boot to record");
            return None;
        };
        let shared = self.shared.upgrade()?;
        let written = shared.state.store().local(|sql| {
            sql.execute(
                "INSERT OR REPLACE INTO process_groups (grp, started, boot) VALUES (?1, ?2, ?3)",
                params![record.group, record.started, record.boot],
            )?;
            if let Some(run) = run {
                sql.execute(
                    "INSERT OR REPLACE INTO automation_groups (grp, started, run) VALUES (?1, ?2, ?3)",
                    params![record.group, record.started, run.to_string()],
                )?;
            } else {
                sql.execute(
                    "DELETE FROM automation_groups WHERE grp = ?1 AND started = ?2",
                    params![record.group, record.started],
                )?;
            }
            Ok(())
        });
        match written {
            Ok(()) => Some(Entry {
                shared: Weak::clone(&self.shared),
                record,
            }),
            Err(error) => {
                tracing::warn!(%error, group, "couldn't record a process group; a crash would leave it running");
                None
            }
        }
    }
}

/// One row, which goes when the entry does.
#[derive(Debug)]
struct Entry {
    shared: Weak<Shared>,
    record: Record,
}

impl Drop for Entry {
    fn drop(&mut self) {
        let Some(shared) = self.shared.upgrade() else {
            return;
        };
        if let Err(error) = shared.state.store().local(|sql| forget(sql, &self.record)) {
            tracing::warn!(%error, group = self.record.group, "couldn't remove a process group's row");
        }
    }
}

/// Removes `record`'s row, and that it was a run's.
fn forget(sql: &rusqlite::Transaction<'_>, record: &Record) -> Result<(), StoreError> {
    for table in ["process_groups", "automation_groups"] {
        sql.execute(
            &format!("DELETE FROM {table} WHERE grp = ?1 AND started = ?2"),
            params![record.group, record.started],
        )?;
    }
    Ok(())
}

/// Stops the process groups a dead daemon left on the store's list and
/// removes their rows; a row the system won't say enough about to judge
/// stays for the next start (`Record::verdict`), and so does the row of a group
/// that outlived its `SIGKILL`. Groups get `SIGTERM`, a
/// few seconds, then `SIGKILL`; the wait is shared, however many there are.
///
/// The rows go only after the processes do, so a daemon that dies in the
/// middle of a sweep leaves them for the next one. `shared` holds the list.
///
/// Call it once the daemon holds the socket and before anything starts a
/// group: until then another daemon's groups may be on the list, and after
/// it this one's are.
pub(crate) fn sweep(shared: &Shared) {
    settle(shared, EVERY_ROW, Graces::SWEEP, &Probe::SYSTEM);
}

/// Tries again what the sweep at start couldn't settle of the automations'
/// groups. It leaves alone the groups of this daemon's own runs, which are
/// queued or running. It can wait for processes to end: call it off the async
/// threads.
///
/// # Returns
///
/// Whether any is still unsettled, which is also so when the store can't say.
pub(crate) fn retry_automations(shared: &Shared) -> bool {
    retry_with(shared, Graces::SWEEP, &Probe::SYSTEM)
}

/// [`retry_automations`] with `graces` and `probe` spelled out.
fn retry_with(shared: &Shared, graces: Graces, probe: &Probe) -> bool {
    settle(shared, LEFT_BY_RUNS, graces, probe);
    automations_left(shared)
}

/// Whether a command of a dead daemon's automation may still run, which is
/// also so when the store can't say.
pub(crate) fn automations_left(shared: &Shared) -> bool {
    match shared.state.store().read(|sql| rows(sql, LEFT_BY_RUNS)) {
        Ok(left) => !left.is_empty(),
        Err(error) => {
            tracing::warn!(%error, "couldn't tell whether an automation's processes are left");
            true
        }
    }
}

/// Whether groups of the `projects` in `shared`, or unaccounted groups, remain.
/// Read errors conservatively hold every scope.
pub(crate) fn automations_left_for(shared: &Shared, projects: &[ensemblr_core::ProjectId]) -> bool {
    if unknown_left(shared) {
        return true;
    }
    shared.state.store().read(|sql| {
        let mut query = sql.prepare("SELECT DISTINCT r.project FROM process_groups JOIN automation_groups USING (grp, started) JOIN automation_runs r ON r.id = automation_groups.run")?;
        let rows = query.query_map([], |row| row.get::<_, String>(0))?;
        for row in rows {
            let text = row?;
            if projects.iter().any(|project| project.to_string() == text) { return Ok(true); }
        }
        Ok(false)
    }).unwrap_or(true)
}

/// Whether a process an earlier daemon left may be a run of any Project, since
/// nothing says what it was, which is also so when the store can't say.
pub(crate) fn unknown_left(shared: &Shared) -> bool {
    let left = shared.state.store().read(|sql| {
        Ok(sql.query_row(
            "SELECT EXISTS (SELECT 1 FROM automation_groups
                 JOIN process_groups USING (grp, started)
                 LEFT JOIN automation_runs ON automation_runs.id = automation_groups.run
                 WHERE run = ?1 OR automation_runs.id IS NULL)",
            [UNKNOWN_RUN],
            |row| row.get(0),
        )?)
    });
    left.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't tell whether processes of an earlier daemon are left");
        true
    })
}

/// Every group on the list.
const EVERY_ROW: &str = "SELECT grp, started, boot FROM process_groups";

/// The groups of automation runs that no run of this daemon still has.
const LEFT_BY_RUNS: &str = "SELECT grp, started, boot FROM process_groups
    JOIN automation_groups USING (grp, started)
    WHERE run NOT IN (SELECT id FROM automation_runs WHERE outcome IN ('queued', 'running'))";

/// Judges the groups `query` lists, stops the ones a dead daemon left and
/// removes the row of each that is gone. The rows go last, so a daemon that
/// dies in the middle leaves them for the next one.
fn settle(shared: &Shared, query: &str, graces: Graces, probe: &Probe) {
    let records = match shared.state.store().read(|sql| rows(sql, query)) {
        Ok(records) => records,
        Err(error) => {
            tracing::warn!(%error, "couldn't look for processes a crashed daemon left");
            return;
        }
    };
    if records.is_empty() {
        return;
    }
    let judged: Vec<(Record, Verdict)> = records
        .into_iter()
        .map(|record| {
            let verdict = record.verdict(probe);
            (record, verdict)
        })
        .collect();
    stop_judged(&judged, graces);
    let settled: Vec<&Record> = judged
        .iter()
        .filter(|(_, verdict)| match verdict {
            Verdict::Stop(group) => !exists(*group),
            Verdict::Drop => true,
            Verdict::Keep => false,
        })
        .map(|(record, _)| record)
        .collect();
    let removed = shared.state.store().local(|sql| {
        for record in &settled {
            forget(sql, record)?;
        }
        Ok(())
    });
    if let Err(error) = removed {
        tracing::warn!(%error, "couldn't remove the rows of leftover process groups");
    }
}

/// The rows `query` lists, each a group, its start and its boot.
fn rows(sql: &rusqlite::Connection, query: &str) -> Result<Vec<Record>, StoreError> {
    let mut select = sql.prepare(query)?;
    let records = select
        .query_map([], |row| {
            Ok(Record {
                group: row.get(0)?,
                started: row.get(1)?,
                boot: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(records)
}

#[cfg(test)]
mod tests;
