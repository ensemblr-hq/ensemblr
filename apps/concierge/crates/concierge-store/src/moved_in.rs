//! Which of this Machine's own events a move copied into the stream of an
//! Account, and so go to its server marked as moved in (ADR 0133).
//!
//! The store keeps them in `meta`, one key per stream, as runs of sequence
//! numbers: a move writes its copies one after another. It is this
//! Machine's own, never replicates and never rebuilds, like the stream's
//! numbering, and needs no table a build from before would not know.

use concierge_core::MachineId;
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};

use crate::error::StoreError;

/// The meta key of `stream`'s runs.
fn key(stream: MachineId) -> String {
    format!("moved-in:{}", stream.uuid())
}

/// The runs of `stream`'s sequence numbers a move copied in, each from its
/// first to its last.
pub(crate) fn runs(
    connection: &Connection,
    stream: MachineId,
) -> Result<Vec<(u64, u64)>, StoreError> {
    let value: Option<String> = connection
        .prepare_cached("SELECT value FROM meta WHERE key = ?1")?
        .query_row(params![key(stream)], |row| row.get(0))
        .optional()?;
    value.as_deref().map_or_else(|| Ok(Vec::new()), read)
}

/// Runs written as `first-last`, separated by commas.
fn read(value: &str) -> Result<Vec<(u64, u64)>, StoreError> {
    let corrupt = || StoreError::Corrupt {
        reason: format!("the events a move copied in: {value:?}"),
    };
    value
        .split(',')
        .map(|run| {
            let (first, last) = run.split_once('-').ok_or_else(corrupt)?;
            Ok((
                first.parse().map_err(|_| corrupt())?,
                last.parse().map_err(|_| corrupt())?,
            ))
        })
        .collect()
}

/// Notes that a move copied `stream`'s events `first` to `last` in.
pub(crate) fn note(
    transaction: &Transaction<'_>,
    stream: MachineId,
    first: u64,
    last: u64,
) -> Result<(), StoreError> {
    let mut runs = runs(transaction, stream)?;
    runs.push((first, last));
    let value = runs
        .iter()
        .map(|(first, last)| format!("{first}-{last}"))
        .collect::<Vec<_>>()
        .join(",");
    transaction
        .prepare_cached("INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)")?
        .execute(params![key(stream), value])?;
    Ok(())
}

/// Whether `runs` hold `sequence`.
pub(crate) fn holds(runs: &[(u64, u64)], sequence: u64) -> bool {
    runs.iter()
        .any(|(first, last)| (*first..=*last).contains(&sequence))
}

/// Forgets the runs of `streams`, which signing out deleted.
pub(crate) fn forget(
    transaction: &Transaction<'_>,
    streams: impl IntoIterator<Item = MachineId>,
) -> Result<(), StoreError> {
    let mut delete = transaction.prepare_cached("DELETE FROM meta WHERE key = ?1")?;
    for stream in streams {
        delete.execute(params![key(stream)])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{holds, read};

    #[test]
    fn runs_read_back_and_hold_their_ends() {
        let runs = read("3-5,9-9").unwrap();
        assert_eq!(runs, [(3, 5), (9, 9)]);
        assert!(holds(&runs, 3) && holds(&runs, 5) && holds(&runs, 9));
        assert!(!holds(&runs, 2) && !holds(&runs, 6));
        assert!(read("3").is_err());
    }
}
