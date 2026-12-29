//! Durable Project domains and live Session source snapshots.

use super::{
    BTreeMap, BTreeSet, Connection, PickedSession, ProjectId, Resolved, SessionId, Shared,
    StoreError, TakesFrom, Transaction, runner,
};
use ensemblr_core::fleet::MachineKey;

/// The Project map as it is saved, with the key of the Fleet member it is of.
type Saved = (Option<MachineKey>, BTreeMap<ProjectId, Resolved>);

/// Reads the last Project domains of `shared`'s current Fleet.
/// # Errors
/// Returns corrupt data or failed storage reads.
pub(super) fn resolved(shared: &Shared) -> Result<BTreeMap<ProjectId, Resolved>, StoreError> {
    let key = shared.fleet.secret().map(|secret| secret.public());
    shared.state.store().read(|sql| resolved_in(sql, key))
}

/// Reads from `sql` the Project domains saved under `key`; another Fleet's are none.
/// # Errors
/// Returns corrupt data or failed storage reads.
fn resolved_in(
    sql: &Connection,
    key: Option<MachineKey>,
) -> Result<BTreeMap<ProjectId, Resolved>, StoreError> {
    let Some(text) = crate::store::local_setting(sql, "fleet.project_sources")? else {
        return Ok(BTreeMap::new());
    };
    let (stored, projects): Saved =
        serde_json::from_str(&text).map_err(|error| StoreError::Encode(error.to_string()))?;
    Ok(if stored == key {
        projects
    } else {
        BTreeMap::new()
    })
}

/// Changes the saved Project domains of `shared` as `change` says, in one
/// transaction under the change lock `_turn`, so no write is lost to another.
/// Returns what `change` returns.
/// # Errors
/// Returns corrupt data, serialization or storage failures.
pub(super) fn edit<T>(
    shared: &Shared,
    _turn: &runner::Turn,
    change: impl FnOnce(&mut BTreeMap<ProjectId, Resolved>) -> T,
) -> Result<T, StoreError> {
    let key = shared.fleet.secret().map(|secret| secret.public());
    shared.state.store().local(|sql| {
        let mut projects = resolved_in(sql, key)?;
        let answer = change(&mut projects);
        let text = serde_json::to_string(&(key, projects))
            .map_err(|error| StoreError::Encode(error.to_string()))?;
        crate::store::put_local_setting(sql, "fleet.project_sources", Some(&text))?;
        Ok(answer)
    })
}

/// Captures exact `sources` for `session` in its opening transaction `sql`.
/// # Errors
/// Returns corrupt snapshots, serialization failures or refused SQL writes.
pub(in crate::automation::pickup) fn capture(
    sql: &Transaction<'_>,
    session: SessionId,
    sources: &BTreeSet<TakesFrom>,
) -> Result<(), StoreError> {
    let mut all = captures(sql)?;
    all.insert(session, sources.clone());
    write_captures(sql, &all)
}

/// Writes Session domains `all` through `sql`.
/// # Errors
/// Returns serialization or SQL failures.
fn write_captures(
    sql: &Transaction<'_>,
    all: &BTreeMap<SessionId, BTreeSet<TakesFrom>>,
) -> Result<(), StoreError> {
    let text = serde_json::to_string(all).map_err(|error| StoreError::Encode(error.to_string()))?;
    crate::store::put_local_setting(sql, "fleet.pickup_sources", Some(&text))
}

/// Reads Session source snapshots from `sql`, returning an empty map before upgrade.
/// # Errors
/// Returns failed SQL reads or malformed snapshots.
pub(super) fn captures(
    sql: &Connection,
) -> Result<BTreeMap<SessionId, BTreeSet<TakesFrom>>, StoreError> {
    match crate::store::local_setting(sql, "fleet.pickup_sources")? {
        None => Ok(BTreeMap::new()),
        Some(text) => {
            serde_json::from_str(&text).map_err(|error| StoreError::Encode(error.to_string()))
        }
    }
}

/// Drops the snapshots of Sessions other than `picked`, those of live pickup
/// Workspaces, and the domains of removed Projects. An opening Session holds
/// the change lock `turn` until its record is installed, so none is missed.
/// # Errors
/// Returns failed reads or writes.
pub(super) fn prune(
    shared: &Shared,
    turn: &runner::Turn,
    picked: &[PickedSession],
) -> Result<(), StoreError> {
    let live: BTreeSet<_> = picked.iter().map(|picked| picked.session).collect();
    shared.state.store().local(|sql| {
        let all = captures(sql)?;
        let kept = all
            .iter()
            .filter(|(session, _)| live.contains(session))
            .map(|(session, sources)| (*session, sources.clone()))
            .collect();
        if all != kept {
            write_captures(sql, &kept)?;
        }
        Ok(())
    })?;
    let known: BTreeSet<_> = shared.state.records().projects.keys().copied().collect();
    if resolved(shared)?
        .keys()
        .all(|project| known.contains(project))
    {
        return Ok(());
    }
    edit(shared, turn, |projects| {
        projects.retain(|project, _| known.contains(project));
    })
}
