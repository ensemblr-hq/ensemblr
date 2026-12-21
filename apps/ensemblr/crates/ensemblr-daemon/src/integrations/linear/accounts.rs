//! `linear_accounts`: one row per organization, its identity, when its
//! access token expires and whether it must be connected again. The
//! tokens are in the keyring, never here.

use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::integrations::{LinearAccountId, LinearOrganizationId};
use ensemblr_protocol::LinearAccountInfo;
use rusqlite::{Connection, OptionalExtension as _, Row as SqlRow, params};

use crate::shared::Shared;
use crate::store::StoreError;

/// An account's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) id: LinearAccountId,
    pub(crate) organization: LinearOrganizationId,
    pub(crate) organization_name: String,
    pub(crate) url_key: String,
    pub(crate) viewer_id: String,
    pub(crate) viewer_name: String,
    /// When its access token expires, ms since the epoch.
    pub(crate) access_expires_at: i64,
    /// Its refresh token was refused.
    pub(crate) reconnect: bool,
    /// A refused pair is waiting for an unreachable Fleet member.
    pub(crate) waiting: bool,
    /// The OAuth client that issued this authorization, absent before migration.
    pub(crate) client_id: Option<String>,
}

impl Row {
    /// What a Fleet calls it.
    pub(crate) fn item(&self) -> ItemKey {
        ItemKey::Linear {
            organization: self.organization.as_str().to_owned(),
        }
    }

    /// It, as the Integrations pane shows it.
    pub(crate) fn info(&self) -> LinearAccountInfo {
        LinearAccountInfo {
            capabilities: ensemblr_core::integrations::IssueCapabilities {
                label_filter: true,
                assignee_filter: true,
                search: true,
                create: true,
                update_state: true,
                container_filter: true,
                update_assignee: true,
                update_priority: true,
                comments: true,
                assets: true,
            },
            id: self.id,
            organization: self.organization.clone(),
            organization_name: self.organization_name.clone(),
            url_key: self.url_key.clone(),
            viewer_id: self.viewer_id.clone(),
            viewer_name: self.viewer_name.clone(),
            state: if self.waiting {
                ensemblr_protocol::TrackerAccountState::WaitingForFleet
            } else {
                super::state_of(self.reconnect)
            },
        }
    }
}

const COLUMNS: &str = "id, organization_id, organization_name, url_key, viewer_id, viewer_name, \
                       access_expires_at, state, client_id";

/// Decodes the account columns in `sql`, returning its local identity and state.
/// # Errors
/// Returns invalid or missing column failures.
fn row(sql: &SqlRow<'_>) -> rusqlite::Result<Row> {
    let id: String = sql.get(0)?;
    Ok(Row {
        id: id.parse().map_err(|_| {
            rusqlite::Error::InvalidColumnType(0, "id".to_owned(), rusqlite::types::Type::Text)
        })?,
        organization: LinearOrganizationId::new(sql.get::<_, String>(1)?),
        organization_name: sql.get(2)?,
        url_key: sql.get(3)?,
        viewer_id: sql.get(4)?,
        viewer_name: sql.get(5)?,
        access_expires_at: sql.get(6)?,
        reconnect: sql.get::<_, String>(7)? == "reconnect_required",
        waiting: sql.get::<_, String>(7)? == "waiting_for_fleet",
        client_id: sql.get(8)?,
    })
}

fn read<T>(shared: &Shared, read: impl FnOnce(&Connection) -> Result<T, StoreError>) -> Option<T> {
    match shared.state.store().read(read) {
        Ok(found) => Some(found),
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Linear accounts");
            None
        }
    }
}

/// Every account, oldest first.
pub(crate) fn all(shared: &Shared) -> Vec<Row> {
    try_all(shared).unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read the Linear accounts");
        Vec::new()
    })
}

/// Returns accounts from `shared` without hiding failed reads.
/// # Errors
/// Returns a database or decoding failure.
pub(crate) fn try_all(shared: &Shared) -> Result<Vec<Row>, StoreError> {
    shared.state.store().read(|db| {
        let mut statement = db.prepare(&format!(
            "SELECT {COLUMNS} FROM linear_accounts ORDER BY added_at, id"
        ))?;
        let rows = statement.query_map([], row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}

/// The account `id`.
pub(crate) fn get(shared: &Shared, id: LinearAccountId) -> Option<Row> {
    read(shared, |db| {
        Ok(db
            .query_row(
                &format!("SELECT {COLUMNS} FROM linear_accounts WHERE id = ?1"),
                params![id.to_string()],
                row,
            )
            .optional()?)
    })
    .flatten()
}

/// The account of `organization`.
pub(crate) fn by_organization(shared: &Shared, organization: &LinearOrganizationId) -> Option<Row> {
    read(shared, |db| {
        Ok(db
            .query_row(
                &format!("SELECT {COLUMNS} FROM linear_accounts WHERE organization_id = ?1"),
                params![organization.as_str()],
                row,
            )
            .optional()?)
    })
    .flatten()
}

/// Returns the gate that keeps operations on `account` from crossing a
/// credential replacement or sign-out.
pub(crate) fn credentials(
    shared: &Shared,
    account: LinearAccountId,
) -> std::sync::Arc<tokio::sync::RwLock<()>> {
    std::sync::Arc::clone(
        crate::state::lock(&shared.integrations.linear.credentials)
            .entry(account)
            .or_default(),
    )
}

/// Writes `account` as connected: a new organization gets `account.id`,
/// one already in `shared` keeps its id and gets the rest. Returns that id.
/// # Errors
/// Returns a storage failure.
#[cfg(test)]
pub(crate) fn upsert(shared: &Shared, account: &Row) -> Result<LinearAccountId, StoreError> {
    let id = by_organization(shared, &account.organization).map_or(account.id, |held| held.id);
    shared.state.store().local(|sql| save(sql, account))?;
    Ok(id)
}

/// Saves `account` in transaction `sql`, returning the database result.
/// # Errors
/// Returns a database failure.
pub(crate) fn save(sql: &rusqlite::Transaction<'_>, account: &Row) -> Result<(), StoreError> {
    let id = account.id;
    sql.execute(
            "INSERT INTO linear_accounts (id, organization_id, organization_name, url_key, \
             viewer_id, viewer_name, access_expires_at, state, added_at, client_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'connected', ?8, ?9) \
             ON CONFLICT(organization_id) DO UPDATE SET organization_name = excluded.organization_name, \
             url_key = excluded.url_key, viewer_id = excluded.viewer_id, \
             viewer_name = excluded.viewer_name, access_expires_at = excluded.access_expires_at, \
             state = 'connected', client_id = excluded.client_id",
            params![
                id.to_string(),
                account.organization.as_str(),
                account.organization_name,
                account.url_key,
                account.viewer_id,
                account.viewer_name,
                account.access_expires_at,
                super::now_ms(),
                account.client_id,
            ],
        )?;
    Ok(())
}

/// Sets `id`'s waiting state in `shared`, returning the storage result.
/// # Errors
/// Returns a database failure.
pub(crate) fn wait_for_fleet(shared: &Shared, id: LinearAccountId) -> Result<(), StoreError> {
    shared.state.store().local(|sql| {
        sql.execute(
            "UPDATE linear_accounts SET state = 'waiting_for_fleet' WHERE id = ?1",
            [id.to_string()],
        )?;
        Ok(())
    })
}

/// `id`'s access token now expires at `at`.
#[cfg(test)]
pub(crate) fn set_expiry(shared: &Shared, id: LinearAccountId, at: i64) -> Result<(), StoreError> {
    shared.state.store().local(|sql| {
        sql.execute(
            "UPDATE linear_accounts SET access_expires_at = ?2 WHERE id = ?1",
            params![id.to_string(), at],
        )?;
        Ok(())
    })
}

/// `id` must be connected again. Whether it changed.
pub(crate) fn require_reconnect(shared: &Shared, id: LinearAccountId) -> bool {
    let mut changed = false;
    let written = shared.state.store().local(|sql| {
        changed = sql.execute(
            "UPDATE linear_accounts SET state = 'reconnect_required' \
             WHERE id = ?1 AND state != 'reconnect_required'",
            params![id.to_string()],
        )? > 0;
        Ok(())
    });
    if let Err(error) = written {
        tracing::warn!(%error, "couldn't mark a Linear account for reconnecting");
    }
    changed
}

/// Disables `account` and clears its cache before writing a different
/// viewer's credentials. The account stays disabled if installation stops.
pub(super) fn prepare_replacement(
    shared: &Shared,
    account: LinearAccountId,
) -> Result<(), StoreError> {
    shared.state.store().local(|sql| {
        sql.execute(
            "UPDATE linear_accounts SET state = 'reconnect_required' WHERE id = ?1",
            [account.to_string()],
        )?;
        clear_cache(sql, account)
    })
}

/// Removes the account `id` of `linear_accounts` and its cache in the
/// transaction `sql`.
///
/// # Errors
///
/// Returns the database's failure.
pub(crate) fn delete_rows(
    sql: &rusqlite::Transaction<'_>,
    id: LinearAccountId,
) -> Result<(), StoreError> {
    clear_cache(sql, id)?;
    sql.execute(
        "DELETE FROM linear_accounts WHERE id = ?1",
        [id.to_string()],
    )?;
    Ok(())
}

/// Whether `shared` has a Linear account `id`, as its text form.
pub(crate) fn has(shared: &Shared, id: &str) -> bool {
    let read = shared.state.store().read(|sql| {
        Ok(sql.query_row(
            "SELECT count(*) FROM linear_accounts WHERE id = ?1",
            [id],
            |row| row.get::<_, u32>(0),
        )?)
    });
    !matches!(read, Ok(0))
}

/// Clears the cached rows, tables and Backlog source for `account` in `sql`.
fn clear_cache(
    sql: &rusqlite::Transaction<'_>,
    account: LinearAccountId,
) -> Result<(), StoreError> {
    let id = account.to_string();
    sql.execute("DELETE FROM linear_issues WHERE account = ?1", [&id])?;
    sql.execute("DELETE FROM linear_metadata WHERE account = ?1", [&id])?;
    sql.execute(
        "DELETE FROM tracker_sources WHERE source = ?1",
        [format!("linear:{id}")],
    )?;
    Ok(())
}
