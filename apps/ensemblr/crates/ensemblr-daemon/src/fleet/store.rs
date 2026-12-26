//! The list in SQLite: members and removed keys, read at start and written in
//! one transaction per change (ADR 0192). The setting rides `local_settings`.
//!
//! The tables are local: another Machine's list reaches this one only by a
//! merge (ADR 0195), never by the log's sync.

use ensemblr_core::fleet::automations::Duty;
use ensemblr_core::fleet::{FleetList, FleetMember, ListenSetting, MachineKey, Removal};
use rusqlite::{Connection, Transaction, params};

use crate::state::State;
use crate::store::{Store, StoreError, local_setting, put_local_setting};

/// The Fleet's tables, appended to the store's migrations (phase 19, D2).
/// A member is the JSON of its `FleetMember`, filed under its key's hex; a
/// removed key keeps who removed it.
pub(crate) const MIGRATION: &str = r"
CREATE TABLE fleet_members (
    key TEXT PRIMARY KEY,
    member TEXT NOT NULL
) STRICT;

CREATE TABLE fleet_removed (
    key TEXT PRIMARY KEY,
    removed_by TEXT NOT NULL
) STRICT;
";

/// `local_settings`' key for the listen setting.
const SETTING_KEY: &str = "fleet.listen";

/// `local_settings`' key that is set from the transaction that forgets a Fleet
/// until the one that clears its list, so a daemon that stops in between
/// finishes leaving, with or without the key (ADR 0276).
const LEAVING_KEY: &str = "fleet.leaving";

fn encode(error: impl std::fmt::Display) -> StoreError {
    StoreError::Encode(error.to_string())
}

fn key_of(text: &str) -> Result<MachineKey, StoreError> {
    MachineKey::from_hex(text).map_err(encode)
}

/// The list and the setting the store holds.
pub(super) fn load(state: &State) -> Result<(FleetList, ListenSetting), StoreError> {
    let store = state.store();
    Ok((read_list(&store)?, read_setting(&store)?))
}

/// Every Machine's duty (ADR 0276).
///
/// # Errors
///
/// When the table can't be read or a row isn't a duty.
fn read_duties(connection: &Connection) -> Result<Vec<(MachineKey, Duty)>, StoreError> {
    let mut duties = connection.prepare("SELECT key, duty FROM fleet_automations")?;
    let rows = duties.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    rows.map(|row| {
        let (key, duty) = row?;
        Ok((key_of(&key)?, serde_json::from_str(&duty).map_err(encode)?))
    })
    .collect()
}

/// The list `store` holds: members, removed keys and duties.
///
/// # Errors
///
/// When a table can't be read or a row is corrupt.
fn read_list(store: &Store) -> Result<FleetList, StoreError> {
    store.read(|connection| {
        let mut list = FleetList::default();
        let mut members = connection.prepare("SELECT key, member FROM fleet_members")?;
        let rows = members.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (key, member) = row?;
            let member: FleetMember = serde_json::from_str(&member).map_err(encode)?;
            list.members.insert(key_of(&key)?, member);
        }
        let mut removed = connection.prepare("SELECT key, removed_by FROM fleet_removed")?;
        let rows = removed.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (key, removed_by) = row?;
            let key = key_of(&key)?;
            list.removed.insert(
                key,
                Removal {
                    key,
                    removed_by: key_of(&removed_by)?,
                },
            );
        }
        list.automations = read_duties(connection)?.into_iter().collect();
        Ok(list)
    })
}

fn read_setting(store: &Store) -> Result<ListenSetting, StoreError> {
    let text = store.read(|connection| local_setting(connection, SETTING_KEY))?;
    match text {
        Some(text) => serde_json::from_str(&text).map_err(encode),
        None => Ok(ListenSetting::default()),
    }
}

/// Replaces the stored list with `list`, in one transaction.
pub(super) fn write_list(state: &State, list: &FleetList) -> Result<(), StoreError> {
    put_list(&mut state.store(), list)
}

fn put_list(store: &mut Store, list: &FleetList) -> Result<(), StoreError> {
    store.local(|sql| insert_list(sql, list))
}

/// Notes in `sql` that this Machine is leaving its Fleet, until [`clear`].
///
/// # Errors
///
/// When the store refuses.
pub(super) fn mark_leaving(sql: &Transaction<'_>) -> Result<(), StoreError> {
    put_local_setting(sql, LEAVING_KEY, Some("1"))
}

/// Whether this Machine forgot its Fleet and hasn't cleared its list yet.
///
/// # Errors
///
/// When the store can't be read.
pub(super) fn is_leaving(state: &State) -> Result<bool, StoreError> {
    let held = state
        .store()
        .read(|connection| local_setting(connection, LEAVING_KEY))?;
    Ok(held.is_some())
}

/// The last step of leaving, in one transaction: the list is empty and this
/// Machine is no longer leaving.
///
/// # Errors
///
/// When the store refuses; it is then still leaving.
pub(super) fn clear(state: &State) -> Result<(), StoreError> {
    state.store().local(|sql| {
        insert_list(sql, &FleetList::default())?;
        put_local_setting(sql, LEAVING_KEY, None)
    })
}

/// Replaces the stored list with `list` in the transaction `sql`, the duties
/// with the members they are of.
///
/// # Errors
///
/// When the store refuses; the caller's transaction then changes nothing.
pub(super) fn insert_list(sql: &Transaction<'_>, list: &FleetList) -> Result<(), StoreError> {
    sql.execute("DELETE FROM fleet_members", [])?;
    sql.execute("DELETE FROM fleet_removed", [])?;
    sql.execute("DELETE FROM fleet_automations", [])?;
    for (key, member) in &list.members {
        let member = serde_json::to_string(member).map_err(encode)?;
        sql.execute(
            "INSERT INTO fleet_members (key, member) VALUES (?1, ?2)",
            params![key.to_hex(), member],
        )?;
    }
    for (key, removal) in &list.removed {
        sql.execute(
            "INSERT INTO fleet_removed (key, removed_by) VALUES (?1, ?2)",
            params![key.to_hex(), removal.removed_by.to_hex()],
        )?;
    }
    for (key, duty) in list.automations.iter() {
        let duty = serde_json::to_string(&duty).map_err(encode)?;
        sql.execute(
            "INSERT INTO fleet_automations (key, duty) VALUES (?1, ?2)",
            params![key.to_hex(), duty],
        )?;
    }
    Ok(())
}

/// Keeps the listen setting.
pub(super) fn write_setting(state: &State, setting: &ListenSetting) -> Result<(), StoreError> {
    let text = serde_json::to_string(setting).map_err(encode)?;
    state
        .store()
        .local(|sql| put_local_setting(sql, SETTING_KEY, Some(&text)))
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use ensemblr_core::EnvironmentId;
    use ensemblr_core::fleet::automations::{joined, select};
    use ensemblr_core::fleet::{FleetList, FleetMember, ListenSetting, MachineKey, Removal};

    use super::{put_list, read_list, read_setting};
    use crate::store::Store;

    fn key(byte: u8) -> MachineKey {
        MachineKey([byte; 32])
    }

    fn member(byte: u8) -> FleetMember {
        FleetMember {
            key: key(byte),
            environment: EnvironmentId::from_uuid(uuid::Uuid::from_u128(u128::from(byte))),
            name: format!("machine-{byte}"),
            added_by: key(1),
            revision: 3,
            addresses: vec![IpAddr::V4(Ipv4Addr::new(10, 0, 0, byte))],
            hostnames: vec!["m.example".to_owned()],
            port: 7363,
        }
    }

    #[test]
    fn the_migration_makes_tables_a_list_round_trips_through() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(&directory.path().join("db.sqlite")).unwrap();
        let mut list = FleetList::default();
        list.members.insert(key(1), member(1));
        list.members.insert(key(2), member(2));
        list.removed.insert(
            key(9),
            Removal {
                key: key(9),
                removed_by: key(1),
            },
        );
        let list = select(&joined(&list, key(1)), key(2), key(1));
        put_list(&mut store, &list).unwrap();

        // A second write replaces the first.
        let mut smaller = list.clone();
        smaller.members.remove(&key(2));
        smaller.automations = joined(&FleetList::default(), key(1)).automations;
        put_list(&mut store, &smaller).unwrap();
        assert_eq!(read_list(&store).unwrap(), smaller);
        put_list(&mut store, &list).unwrap();

        assert_eq!(read_list(&store).unwrap(), list);
        assert_eq!(read_setting(&store).unwrap(), ListenSetting::default());
    }
}
