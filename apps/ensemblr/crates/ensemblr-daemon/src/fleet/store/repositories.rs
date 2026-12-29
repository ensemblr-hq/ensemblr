//! Rollback-compatible repository rows and source publications, bound to a Fleet key.

use ensemblr_core::fleet::{FleetList, MachineKey};
use rusqlite::{Connection, Transaction, params};

use super::{encode, key_of, put_json, read_json};
use crate::store::{StoreError, local_setting, put_local_setting};

/// Loads repository state into `list` from `sql` only while it belongs to a Fleet.
/// Returns an error for corrupt rows or failed reads.
pub(super) fn read(sql: &Connection, list: &mut FleetList) -> Result<(), StoreError> {
    if list.members.is_empty() {
        return Ok(());
    }
    let mut query = sql.prepare("SELECT repository, key, duty FROM fleet_repositories")?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    for row in rows {
        let (repository, key, duty) = row?;
        let one = [(key_of(&key)?, serde_json::from_str(&duty).map_err(encode)?)]
            .into_iter()
            .collect();
        let entry = list.repositories.entry(repository).or_default();
        *entry = entry.merge(&one);
    }
    list.takes = read_json(sql, "fleet.takes")?;
    Ok(())
}

/// Replaces repository rows and publications of `list` inside `sql`.
/// Returns a store error on failure; the caller's transaction rolls back.
pub(super) fn write(sql: &Transaction<'_>, list: &FleetList) -> Result<(), StoreError> {
    sql.execute("DELETE FROM fleet_repositories", [])?;
    for (repository, duties) in &list.repositories {
        for (key, duty) in duties.iter() {
            sql.execute(
                "INSERT INTO fleet_repositories (repository, key, duty) VALUES (?1, ?2, ?3)",
                params![
                    repository,
                    key.to_hex(),
                    serde_json::to_string(&duty).map_err(encode)?
                ],
            )?;
        }
    }
    put_json(sql, "fleet.takes", &list.takes)
}

/// Stores the owner `me` alongside repository state in `sql`, returning write errors.
pub(super) fn owner(sql: &Transaction<'_>, me: MachineKey) -> Result<(), StoreError> {
    put_local_setting(sql, "fleet.repository_key", Some(&me.to_hex()))
}

/// Whether repository additions in `sql` belong to `me`, returning read errors.
pub(super) fn matches(sql: &Connection, me: MachineKey) -> Result<bool, StoreError> {
    local_setting(sql, "fleet.repository_key")?.map_or(Ok(false), |key| Ok(key_of(&key)? == me))
}
