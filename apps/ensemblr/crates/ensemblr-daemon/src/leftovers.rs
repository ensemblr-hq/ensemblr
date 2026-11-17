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

use std::sync::{Arc, Weak};

use ensemblr_harness::leftovers::{Graces, Probe, Record, Verdict, stop_judged};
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

impl GroupLedger for Ledger {
    fn started(&self, group: u32) -> Registration {
        Registration::new(self.write(group))
    }
}

impl Ledger {
    /// Writes the row of `group` and returns the entry that removes it.
    /// `None` when there is nothing to write, or it can't be written, which
    /// is logged: a process that isn't on the ledger is a risk, not a reason
    /// to fail its Session or job.
    fn write(&self, group: u32) -> Option<Entry> {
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

/// Removes `record`'s row.
fn forget(sql: &rusqlite::Transaction<'_>, record: &Record) -> Result<(), StoreError> {
    sql.execute(
        "DELETE FROM process_groups WHERE grp = ?1 AND started = ?2",
        params![record.group, record.started],
    )?;
    Ok(())
}

/// Stops the process groups a dead daemon left on the store's list and
/// removes their rows; a row the system won't say enough about to judge
/// stays for the next start (`Record::verdict`). Groups get `SIGTERM`, a
/// few seconds, then `SIGKILL`; the wait is shared, however many there are.
///
/// Call it once the daemon holds the socket and before anything starts a
/// group: until then another daemon's groups may be on the list, and after
/// it this one's are.
pub(crate) fn sweep(shared: &Shared) {
    sweep_with(shared, Graces::SWEEP, &Probe::SYSTEM);
}

fn sweep_with(shared: &Shared, graces: Graces, probe: &Probe) {
    let records = match shared.state.store().read(rows) {
        Ok(records) => records,
        Err(error) => {
            tracing::warn!(%error, "couldn't look for processes a crashed daemon left");
            return;
        }
    };
    let judged: Vec<(Record, Verdict)> = records
        .into_iter()
        .map(|record| {
            let verdict = record.verdict(probe);
            (record, verdict)
        })
        .collect();
    stop_judged(&judged, graces);
    // Only now: a daemon that dies in the middle of this sweep leaves the
    // rows for the next one.
    let removed = shared.state.store().local(|sql| {
        for (record, _) in judged
            .iter()
            .filter(|(_, verdict)| *verdict != Verdict::Keep)
        {
            forget(sql, record)?;
        }
        Ok(())
    });
    if let Err(error) = removed {
        tracing::warn!(%error, "couldn't remove the rows of leftover process groups");
    }
}

/// Every row of the list.
fn rows(sql: &rusqlite::Connection) -> Result<Vec<Record>, StoreError> {
    let mut select = sql.prepare("SELECT grp, started, boot FROM process_groups")?;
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
