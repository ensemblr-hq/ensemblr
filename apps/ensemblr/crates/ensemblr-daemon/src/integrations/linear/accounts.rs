//! `linear_accounts`: one row per organization, its identity, when its
//! access token expires and whether it must be connected again. The
//! tokens are in the keyring, never here.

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
}

impl Row {
    /// It, as the Integrations pane shows it.
    pub(crate) fn info(&self) -> LinearAccountInfo {
        LinearAccountInfo {
            id: self.id,
            organization: self.organization.clone(),
            organization_name: self.organization_name.clone(),
            url_key: self.url_key.clone(),
            viewer_id: self.viewer_id.clone(),
            viewer_name: self.viewer_name.clone(),
            state: super::state_of(self.reconnect),
        }
    }
}

const COLUMNS: &str = "id, organization_id, organization_name, url_key, viewer_id, viewer_name, \
                       access_expires_at, state";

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
    read(shared, |db| {
        let mut statement = db.prepare(&format!(
            "SELECT {COLUMNS} FROM linear_accounts ORDER BY added_at, id"
        ))?;
        let rows = statement.query_map([], row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
    .unwrap_or_default()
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

/// Writes `account` as connected: a new organization gets `account.id`,
/// one already here keeps its id and gets the rest. The id it has.
pub(crate) fn upsert(shared: &Shared, account: &Row) -> Result<LinearAccountId, StoreError> {
    let existing = by_organization(shared, &account.organization).map(|held| held.id);
    let id = existing.unwrap_or(account.id);
    shared.state.store().local(|sql| {
        sql.execute(
            "INSERT INTO linear_accounts (id, organization_id, organization_name, url_key, \
             viewer_id, viewer_name, access_expires_at, state, added_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'connected', ?8) \
             ON CONFLICT(organization_id) DO UPDATE SET organization_name = excluded.organization_name, \
             url_key = excluded.url_key, viewer_id = excluded.viewer_id, \
             viewer_name = excluded.viewer_name, access_expires_at = excluded.access_expires_at, \
             state = 'connected'",
            params![
                id.to_string(),
                account.organization.as_str(),
                account.organization_name,
                account.url_key,
                account.viewer_id,
                account.viewer_name,
                account.access_expires_at,
                super::now_ms(),
            ],
        )?;
        Ok(())
    })?;
    Ok(id)
}

/// `id`'s access token now expires at `at`.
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

/// Forgets `id`: its row, its tables, its cached issues and its source.
pub(crate) fn delete(shared: &Shared, id: LinearAccountId) -> Result<(), StoreError> {
    let id = id.to_string();
    shared.state.store().local(|sql| {
        sql.execute("DELETE FROM linear_issues WHERE account = ?1", params![id])?;
        sql.execute(
            "DELETE FROM linear_metadata WHERE account = ?1",
            params![id],
        )?;
        sql.execute(
            "DELETE FROM tracker_sources WHERE source = ?1",
            params![format!("linear:{id}")],
        )?;
        sql.execute("DELETE FROM linear_accounts WHERE id = ?1", params![id])?;
        Ok(())
    })
}
