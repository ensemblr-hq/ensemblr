//! Local account records; bearer values are held only by the keyring.
use super::{Failure, KaneoAccountId, Shared, problem};
use ensemblr_protocol::{KaneoAccountInfo, KaneoAccountState, KaneoCredentialKind};
use rusqlite::{OptionalExtension as _, params};

/// Reads local identities from `shared`, ordered by id; database failures are logged.
pub(crate) fn all(shared: &Shared) -> Vec<KaneoAccountInfo> {
    match try_all(shared) {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!(%error, "couldn't read Kaneo accounts");
            Vec::new()
        }
    }
}

/// Returns every account from `shared`, preserving read and decoding failures.
/// # Errors
/// Returns a database or account decoding failure.
pub(crate) fn try_all(shared: &Shared) -> Result<Vec<KaneoAccountInfo>, crate::store::StoreError> {
    shared.state.store().read(|db| {
        let mut stmt = db.prepare("SELECT info FROM kaneo_accounts ORDER BY id")?;
        let values = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        values
            .into_iter()
            .map(|value| {
                serde_json::from_str(&value)
                    .map_err(|error| crate::store::StoreError::Encode(error.to_string()))
            })
            .collect()
    })
}
/// Returns the local identity for `id` from `shared`.
/// # Errors
/// Returns Unauthorized if the identity is absent.
pub(crate) fn get(shared: &Shared, id: KaneoAccountId) -> Result<KaneoAccountInfo, Failure> {
    all(shared)
        .into_iter()
        .find(|r| r.id == id)
        .ok_or(problem::shared_failure(
            ensemblr_protocol::TrackerProblem::ReconnectRequired,
        ))
}
/// Saves `info` and its credential `kind` in `shared` without the bearer value,
/// and writes `also` in the same transaction.
/// # Errors
/// Returns Internal if the local transaction fails.
pub(crate) fn save(
    shared: &Shared,
    info: &KaneoAccountInfo,
    kind: KaneoCredentialKind,
    also: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), crate::store::StoreError>,
) -> Result<(), Failure> {
    let data = serde_json::to_string(info).map_err(|_| Failure::Internal)?;
    shared.state.store().local(|sql| {
        sql.execute("INSERT INTO kaneo_accounts(id,address,user_id,info,kind) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET info=excluded.info, kind=excluded.kind", params![info.id.to_string(), info.address, info.user.id, data, serde_json::to_string(&kind).map_err(|error| crate::store::StoreError::Encode(error.to_string()))?])?;
        also(sql)
    }).map_err(|_| Failure::Internal)
}
/// Returns `id`'s credential kind from `shared`.
/// # Errors
/// Returns Internal for corrupt local storage and Unauthorized for absent accounts.
pub(crate) fn kind(shared: &Shared, id: KaneoAccountId) -> Result<KaneoCredentialKind, Failure> {
    let encoded = shared
        .state
        .store()
        .read(|db| {
            Ok(db
                .query_row(
                    "SELECT kind FROM kaneo_accounts WHERE id=?1",
                    [id.to_string()],
                    |r| r.get::<_, String>(0),
                )
                .optional()?)
        })
        .map_err(|_| Failure::Internal)?
        .ok_or(problem::shared_failure(
            ensemblr_protocol::TrackerProblem::ReconnectRequired,
        ))?;
    serde_json::from_str(&encoded).map_err(|_| Failure::Internal)
}
/// Rewrites the record of `info`'s account in `shared`, keeping its credential
/// kind. An account that is gone stays gone: only [`save`] inserts one.
/// # Errors
/// Returns Internal if the local transaction fails.
pub(super) fn update(shared: &Shared, info: &KaneoAccountInfo) -> Result<(), Failure> {
    let data = serde_json::to_string(info).map_err(|_| Failure::Internal)?;
    shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE kaneo_accounts SET info=?2 WHERE id=?1",
                params![info.id.to_string(), data],
            )?;
            Ok(())
        })
        .map_err(|_| Failure::Internal)
}
/// Changes `id`'s health in `shared` to `state`.
/// # Errors
/// Returns account lookup or storage failures.
pub(super) fn state(
    shared: &Shared,
    id: KaneoAccountId,
    state: KaneoAccountState,
) -> Result<(), Failure> {
    let row = get(shared, id)?;
    update(shared, &KaneoAccountInfo { state, ..row })
}
/// Forgets `id` and its cached source in `shared`, and writes `also` in the
/// same transaction.
/// # Errors
/// Returns Internal if the transaction fails.
pub(super) fn delete(
    shared: &Shared,
    id: KaneoAccountId,
    also: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<(), crate::store::StoreError>,
) -> Result<(), Failure> {
    shared
        .state
        .store()
        .local(|sql| {
            delete_rows(sql, id)?;
            also(sql)
        })
        .map_err(|_| Failure::Internal)
}
/// Removes `id`'s account and its cached source in the transaction `sql`.
/// # Errors
/// Returns the database's failure.
pub(crate) fn delete_rows(
    sql: &rusqlite::Transaction<'_>,
    id: KaneoAccountId,
) -> Result<(), crate::store::StoreError> {
    for table in ["kaneo_issues", "kaneo_metadata", "kaneo_accounts"] {
        let field = if table == "kaneo_accounts" {
            "id"
        } else {
            "account"
        };
        sql.execute(
            &format!("DELETE FROM {table} WHERE {field}=?1"),
            [id.to_string()],
        )?;
    }
    sql.execute(
        "DELETE FROM tracker_sources WHERE source=?1",
        [format!("kaneo:{id}")],
    )?;
    Ok(())
}
