//! The Shared memory switch (ADR 0318): one row in the store, holding the value
//! and a count of its changes, which two members of a Fleet compare as they
//! exchange memories.

use std::sync::Arc;

use ensemblr_protocol::MemorySwitch;
use rusqlite::{Connection, OptionalExtension as _, params};

use crate::shared::Shared;
use crate::store::StoreError;

/// What a Machine that never changed it holds.
const UNCHANGED: MemorySwitch = MemorySwitch {
    revision: 0,
    on: true,
};

/// This Machine's switch. Reading it writes nothing.
///
/// # Errors
///
/// The store's.
pub(crate) fn current(shared: &Shared) -> Result<MemorySwitch, StoreError> {
    shared.state.store().read(held)
}

/// Turns the switch of `shared` `on` or off, as the user asks. A change takes
/// the next count; asking for what it holds writes nothing.
///
/// Has to be called inside the daemon's runtime.
///
/// # Errors
///
/// The store's. Nothing changed then.
pub(crate) fn set(shared: &Arc<Shared>, on: bool) -> Result<(), StoreError> {
    replace(shared, |ours| {
        (ours.on != on).then(|| MemorySwitch {
            revision: ours.revision + 1,
            on,
        })
    })
}

/// Takes another member's switch `theirs` when it wins, with its count, so the
/// members beyond this one hear of it.
///
/// Has to be called inside the daemon's runtime.
///
/// # Errors
///
/// The store's. Nothing changed then.
pub(crate) fn adopt(shared: &Arc<Shared>, theirs: MemorySwitch) -> Result<(), StoreError> {
    replace(shared, |ours| beats(theirs, ours).then_some(theirs))
}

/// Records what `next` makes of the switch `shared` holds, read and written in
/// one transaction, then announces it and starts the import a switch that
/// came on allows.
///
/// # Remarks
///
/// Announcing takes the list's lock, which is held while the store is read, so
/// it waits until the store's is released.
///
/// # Errors
///
/// The store's.
fn replace(
    shared: &Arc<Shared>,
    next: impl FnOnce(MemorySwitch) -> Option<MemorySwitch>,
) -> Result<(), StoreError> {
    let replaced = shared.state.store().local(|sql| {
        let before = held(sql)?;
        let Some(after) = next(before) else {
            return Ok(None);
        };
        record(sql, after)?;
        Ok(Some((before.on, after.on)))
    })?;
    if let Some((was_on, is_on)) = replaced {
        super::changed(shared);
        if is_on && !was_on {
            super::import::start(shared);
        }
    }
    Ok(())
}

/// Whether `theirs` replaces `ours`: a higher revision, or off at the same
/// one.
const fn beats(theirs: MemorySwitch, ours: MemorySwitch) -> bool {
    theirs.revision > ours.revision || (theirs.revision == ours.revision && !theirs.on && ours.on)
}

/// The switch `sql` records.
fn held(sql: &Connection) -> Result<MemorySwitch, StoreError> {
    let held = sql
        .query_row("SELECT revision, shared FROM memory_switch", [], |row| {
            Ok(MemorySwitch {
                revision: u64::try_from(row.get::<_, i64>(0)?).unwrap_or(0),
                on: row.get(1)?,
            })
        })
        .optional()?;
    Ok(held.unwrap_or(UNCHANGED))
}

/// Records `switch` in `sql`.
fn record(sql: &Connection, switch: MemorySwitch) -> Result<(), StoreError> {
    let revision = i64::try_from(switch.revision).unwrap_or(i64::MAX);
    sql.execute(
        "INSERT INTO memory_switch (one, revision, shared) VALUES (1, ?1, ?2)
         ON CONFLICT (one) DO UPDATE SET revision = ?1, shared = ?2",
        params![revision, switch.on],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{MemorySwitch, beats};

    #[test]
    fn the_later_change_wins_and_off_wins_a_tie() {
        let at = |revision, on| MemorySwitch { revision, on };
        assert!(beats(at(2, true), at(1, false)));
        assert!(!beats(at(1, false), at(2, true)));
        assert!(beats(at(1, false), at(1, true)));
        assert!(!beats(at(1, true), at(1, false)));
        assert!(!beats(at(1, false), at(1, false)));
    }
}
