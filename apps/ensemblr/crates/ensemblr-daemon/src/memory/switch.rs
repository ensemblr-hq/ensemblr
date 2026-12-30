//! The Shared memory switch across a Fleet (ADR 0318): this Machine's value
//! with a count of its changes, which two members compare as they exchange
//! memories.

use std::sync::Arc;

use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_protocol::MemorySwitch;
use rusqlite::{Connection, OptionalExtension as _, params};

use crate::shared::Shared;
use crate::store::StoreError;

/// What a Machine that never changed it holds: the setting's default.
const UNCHANGED: MemorySwitch = MemorySwitch {
    revision: 0,
    on: true,
};

/// This Machine's switch. A setting that no longer says what was recorded,
/// however it was changed, takes the next revision.
///
/// # Errors
///
/// The store's.
pub(crate) fn current(shared: &Shared) -> Result<MemorySwitch, StoreError> {
    let known = crate::user_config::known(shared);
    let on = super::on(shared);
    shared.state.store().local(|sql| {
        let held = held(sql)?;
        if !known || held.on == on {
            return Ok(held);
        }
        let next = MemorySwitch {
            revision: held.revision + 1,
            on,
        };
        record(sql, next)?;
        Ok(next)
    })
}

/// Takes another member's switch `theirs` when it wins: writes the setting,
/// which applies it as the user's own change does, then records it. A setting
/// that can't be written, a locked one say, is left as it is.
///
/// The caller holds the Fleet's `change` lock, so two members' switches are
/// taken one after the other.
pub(crate) async fn adopt(shared: &Arc<Shared>, theirs: MemorySwitch) {
    let ours = match current(shared) {
        Ok(ours) => ours,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Shared memory switch");
            return;
        }
    };
    if !beats(theirs, ours) {
        return;
    }
    if theirs.on != ours.on {
        let change = ConfigChange {
            id: SettingId::SharedMemory,
            value: Some(theirs.on.into()),
        };
        if let Err(failure) = crate::user_config::patch(shared, vec![change]).await {
            tracing::warn!(%failure, "couldn't take the Fleet's Shared memory switch");
            return;
        }
    }
    if super::on(shared) != theirs.on {
        return;
    }
    if let Err(error) = shared.state.store().local(|sql| record(sql, theirs)) {
        tracing::warn!(%error, "couldn't record the Shared memory switch");
    }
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
