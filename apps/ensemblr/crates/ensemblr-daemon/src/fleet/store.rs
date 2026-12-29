//! The list in SQLite: members and removed keys, read at start and written in
//! one transaction per change (ADR 0192). The setting rides `local_settings`,
//! and so do who turns this Machine away and whom a removal still has to
//! reach (ADR 0279).
//!
//! The tables are local: another Machine's list reaches this one only by a
//! merge (ADR 0195), never by the log's sync.

mod repositories;

use std::collections::BTreeSet;

use ensemblr_core::fleet::automations::Duty;
use ensemblr_core::fleet::{FleetList, FleetMember, ListenSetting, MachineKey, Removal};
use rusqlite::{Connection, Transaction, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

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

/// `local_settings`' key for the members that turn this Machine away.
const TURNED_AWAY_KEY: &str = "fleet.turned_away";

/// `local_settings`' key for the removed Machines still to be told.
const UNTOLD_KEY: &str = "fleet.untold";

/// How long after its removal was noted a Machine is still dialed, in seconds:
/// 30 days. One that heard of it from another member can't be reached again,
/// and one that didn't is turned away by whichever it dials.
const TELL_FOR: i64 = 30 * 24 * 60 * 60;

/// A removed Machine that hasn't been told.
#[derive(Debug, Serialize, Deserialize)]
struct Untold {
    /// Its entry as the list last held it, which says where to dial it.
    member: FleetMember,
    /// When the removal was noted, in seconds since the epoch.
    noted: i64,
}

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
        repositories::read(connection, &mut list)?;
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

/// Replaces the stored list with `list` and notes that the Machines `gone`,
/// which it removes, still have to be told as of `now`, in one transaction.
///
/// # Errors
///
/// When the store refuses; it then changes nothing.
pub(super) fn write_list(
    state: &State,
    list: &FleetList,
    gone: &[FleetMember],
    now: i64,
    me: MachineKey,
) -> Result<(), StoreError> {
    put_removal(&mut state.store(), list, gone, now, Some(me))
}

/// [`write_list`] on an open `store`.
///
/// # Errors
///
/// As [`write_list`].
fn put_removal(
    store: &mut Store,
    list: &FleetList,
    gone: &[FleetMember],
    now: i64,
    owner: Option<MachineKey>,
) -> Result<(), StoreError> {
    store.local(|sql| {
        if let Some(owner) = owner {
            repositories::owner(sql, owner)?;
        }
        insert_list(sql, list)?;
        if gone.is_empty() {
            return Ok(());
        }
        let mut untold: Vec<Untold> = read_json(sql, UNTOLD_KEY)?;
        untold.extend(gone.iter().map(|member| Untold {
            member: member.clone(),
            noted: now,
        }));
        put_json(sql, UNTOLD_KEY, &untold)
    })
}

/// The removed Machines that still have to be told as of `now`, in seconds
/// since the epoch. One noted [`TELL_FOR`] ago or longer is forgotten.
///
/// # Errors
///
/// When the store can't be read or written.
pub(crate) fn untold(state: &State, now: i64) -> Result<Vec<FleetMember>, StoreError> {
    untold_in(&mut state.store(), now)
}

/// [`untold`] on an open `store`.
///
/// # Errors
///
/// As [`untold`].
fn untold_in(store: &mut Store, now: i64) -> Result<Vec<FleetMember>, StoreError> {
    store.local(|sql| {
        let mut untold: Vec<Untold> = read_json(sql, UNTOLD_KEY)?;
        let held = untold.len();
        untold.retain(|entry| now.saturating_sub(entry.noted) < TELL_FOR);
        if untold.len() != held {
            put_json(sql, UNTOLD_KEY, &untold)?;
        }
        Ok(untold.into_iter().map(|entry| entry.member).collect())
    })
}

/// Notes that the removed Machine `key` has been told.
///
/// # Errors
///
/// When the store can't be read or written.
pub(super) fn told(state: &State, key: MachineKey) -> Result<(), StoreError> {
    state.store().local(|sql| {
        let mut untold: Vec<Untold> = read_json(sql, UNTOLD_KEY)?;
        untold.retain(|entry| entry.member.key != key);
        put_json(sql, UNTOLD_KEY, &untold)
    })
}

/// The members that turned this Machine away when it last dialed them.
///
/// # Errors
///
/// When the store can't be read.
pub(super) fn turned_away(state: &State) -> Result<BTreeSet<MachineKey>, StoreError> {
    state
        .store()
        .read(|connection| read_json(connection, TURNED_AWAY_KEY))
}

/// Keeps `turned_away` as the members that turn this Machine away.
///
/// # Errors
///
/// When the store refuses.
pub(super) fn write_turned_away(
    state: &State,
    turned_away: &BTreeSet<MachineKey>,
) -> Result<(), StoreError> {
    state
        .store()
        .local(|sql| put_json(sql, TURNED_AWAY_KEY, turned_away))
}

/// What `local_settings` holds as JSON under `key`, or nothing.
///
/// # Errors
///
/// When the row can't be read or isn't a `T`.
fn read_json<T: DeserializeOwned + Default>(
    connection: &Connection,
    key: &str,
) -> Result<T, StoreError> {
    match local_setting(connection, key)? {
        Some(text) => serde_json::from_str(&text).map_err(encode),
        None => Ok(T::default()),
    }
}

/// Keeps `value` as JSON under `key` of `local_settings`, in `sql`.
///
/// # Errors
///
/// When the store refuses.
fn put_json(sql: &Transaction<'_>, key: &str, value: &impl Serialize) -> Result<(), StoreError> {
    let text = serde_json::to_string(value).map_err(encode)?;
    put_local_setting(sql, key, Some(&text))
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
        put_local_setting(sql, TURNED_AWAY_KEY, None)?;
        put_local_setting(sql, UNTOLD_KEY, None)?;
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
    repositories::write(sql, list)
}

/// Keeps the listen setting.
pub(super) fn write_setting(state: &State, setting: &ListenSetting) -> Result<(), StoreError> {
    let text = serde_json::to_string(setting).map_err(encode)?;
    state
        .store()
        .local(|sql| put_local_setting(sql, SETTING_KEY, Some(&text)))
}

/// Drops additions that belong to a prior Fleet key, preserving outstanding charges.
/// Returns whether the stored key matched `me`, or a store error.
pub(super) fn repository_key_matches(state: &State, me: MachineKey) -> Result<bool, StoreError> {
    state.store().read(|sql| repositories::matches(sql, me))
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use ensemblr_core::EnvironmentId;
    use ensemblr_core::fleet::automations::{joined, select};
    use ensemblr_core::fleet::{FleetList, FleetMember, ListenSetting, MachineKey, Removal};

    use super::{TELL_FOR, put_removal, read_list, read_setting, untold_in};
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
    fn a_removed_machine_is_told_for_thirty_days_and_no_longer() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(&directory.path().join("db.sqlite")).unwrap();
        put_removal(&mut store, &FleetList::default(), &[member(2)], 1_000, None).unwrap();

        let last = 1_000 + TELL_FOR - 1;
        assert_eq!(untold_in(&mut store, last).unwrap(), [member(2)]);
        assert_eq!(untold_in(&mut store, last + 1).unwrap(), []);
        assert_eq!(untold_in(&mut store, 1_000).unwrap(), [], "it was dropped");
    }

    #[test]
    fn the_old_tables_read_as_before() {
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
        let list = select(&joined(&list, key(1)), &[], Some(key(2)), key(1)).unwrap();
        put_removal(&mut store, &list, &[], 0, None).unwrap();

        let mut smaller = list.clone();
        smaller.members.remove(&key(2));
        smaller.automations = joined(&FleetList::default(), key(1)).automations;
        put_removal(&mut store, &smaller, &[], 0, None).unwrap();
        assert_eq!(read_list(&store).unwrap(), smaller);
        put_removal(&mut store, &list, &[], 0, None).unwrap();

        assert_eq!(read_list(&store).unwrap(), list);
        assert_eq!(read_setting(&store).unwrap(), ListenSetting::default());
    }

    #[test]
    fn rows_and_takes_survive_a_restart() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("db.sqlite");
        let mut store = Store::open(&path).unwrap();
        let mut list = FleetList::default();
        list.members.insert(key(1), member(1));
        list.members.insert(key(2), member(2));
        let mut list = select(
            &list,
            &["example.test/studio/repo".to_owned()],
            Some(key(2)),
            key(1),
        )
        .unwrap();
        list.takes.insert(
            key(2),
            (
                1,
                [(
                    "example.test/studio/repo".to_owned(),
                    [ensemblr_core::fleet::automations::TakesFrom::Forge {
                        repository: "example.test/studio/repo".to_owned(),
                    }]
                    .into_iter()
                    .collect(),
                )]
                .into_iter()
                .collect(),
            ),
        );
        put_removal(&mut store, &list, &[], 0, Some(key(1))).unwrap();
        drop(store);
        let store = Store::open(&path).unwrap();
        assert_eq!(read_list(&store).unwrap(), list);
        assert!(
            store
                .read(|sql| super::repositories::matches(sql, key(1)))
                .unwrap()
        );
        assert!(
            !store
                .read(|sql| super::repositories::matches(sql, key(2)))
                .unwrap()
        );
    }

    #[test]
    fn rows_of_a_fleet_left_under_the_old_release_are_ignored() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(&directory.path().join("db.sqlite")).unwrap();
        let mut list = FleetList::default();
        list.members.insert(key(1), member(1));
        let list = select(
            &list,
            &["example.test/studio/repo".to_owned()],
            Some(key(1)),
            key(1),
        )
        .unwrap();
        put_removal(&mut store, &list, &[], 0, Some(key(1))).unwrap();
        store
            .local(|sql| {
                sql.execute("DELETE FROM fleet_members", [])?;
                Ok(())
            })
            .unwrap();
        assert!(read_list(&store).unwrap().repositories.is_empty());
    }
}
