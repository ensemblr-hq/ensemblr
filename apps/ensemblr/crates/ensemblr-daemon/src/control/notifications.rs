//! Machine-local unread Concierge fallback notifications (ADR 0252).

use std::collections::BTreeMap;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_protocol::{ConciergeNotification, ControlUpdate, Failure, Response};
use rusqlite::params;

use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;

/// Appended after the existing migrations; historical `LOCAL_V15` remains unchanged.
pub(crate) const MIGRATION: &str = "
CREATE TABLE concierge_notifications (
    id TEXT PRIMARY KEY,
    body TEXT NOT NULL
) STRICT;
";

/// The most unread notifications one snapshot (a subscription's replay or a
/// live update) carries: the newest. Older unread rows stay stored and join
/// the snapshot as newer ones are opened (ADR 0252), so the unread inbox can
/// never outgrow the socket's frame.
pub(crate) const MAX_SNAPSHOT_NOTIFICATIONS: usize = 200;

/// The newest [`MAX_SNAPSHOT_NOTIFICATIONS`] of `notifications`, in
/// creation order.
fn newest(mut notifications: Vec<ConciergeNotification>) -> Vec<ConciergeNotification> {
    let cut = notifications
        .len()
        .saturating_sub(MAX_SNAPSHOT_NOTIFICATIONS);
    notifications.drain(..cut);
    notifications
}

/// Reads `shared`'s newest unread messages, at most
/// [`MAX_SNAPSHOT_NOTIFICATIONS`], in creation order; returns a store error
/// on failure.
pub(super) fn unread(shared: &Shared) -> Result<Vec<ConciergeNotification>, StoreError> {
    shared.state.store().read(read).map(newest)
}

/// Reads the unread notification snapshot from `sql`, returning query or decoding failures.
fn read(sql: &rusqlite::Connection) -> Result<Vec<ConciergeNotification>, StoreError> {
    let mut statement = sql.prepare("SELECT body FROM concierge_notifications ORDER BY id")?;
    let bodies = statement.query_map([], |row| row.get::<_, String>(0))?;
    bodies
        .map(|body| {
            serde_json::from_str(&body?).map_err(|error| StoreError::Encode(error.to_string()))
        })
        .collect()
}

/// Logs `error` and returns the socket's internal failure without exposing database details.
pub(super) fn failed(error: &StoreError) -> Failure {
    tracing::error!(%error, "could not read or clear Concierge notifications");
    Failure::Internal
}

/// Saves `notification` in `shared` before publishing it; returns a store error on failure.
pub(super) fn persist(
    shared: &Arc<Shared>,
    notification: &ConciergeNotification,
) -> Result<(), StoreError> {
    let _serial = lock(&shared.control.notifications);
    let body = serde_json::to_string(notification)
        .map_err(|error| StoreError::Encode(error.to_string()))?;
    let notifications = shared.state.store().local(|sql| {
        sql.execute(
            "INSERT INTO concierge_notifications (id, body) VALUES (?1, ?2)",
            params![notification.id, body],
        )?;
        read(sql)
    })?;
    publish(shared, notifications, Some(notification.workspace));
    Ok(())
}

/// Deletes `id` from `shared` idempotently and returns Done after broadcasting the unread snapshot.
/// Returns an internal failure if persistence cannot complete.
pub(super) fn clear(shared: &Arc<Shared>, id: &str) -> Result<Response, Failure> {
    let _serial = lock(&shared.control.notifications);
    let (workspace, notifications) = shared
        .state
        .store()
        .local(|sql| {
            let before = read(sql)?;
            let workspace = before
                .iter()
                .find(|notice| notice.id == id)
                .map(|notice| notice.workspace);
            sql.execute("DELETE FROM concierge_notifications WHERE id = ?1", [id])?;
            let notifications = before
                .into_iter()
                .filter(|notice| notice.id != id)
                .collect();
            Ok((workspace, notifications))
        })
        .map_err(|error| failed(&error))?;
    publish(shared, notifications, workspace);
    Ok(Response::Done)
}

/// Restores `shared`'s unread Workspace marks at startup; logs a database failure.
pub(crate) fn restore(shared: &Arc<Shared>) {
    match shared.state.store().read(read) {
        Ok(notifications) => publish(shared, notifications, None),
        Err(error) => {
            let _failure = failed(&error);
        }
    }
}

/// Publishes `notifications` (every unread one) through `shared`: marks for
/// every Workspace, including `changed` if cleared, and a snapshot of the
/// newest [`MAX_SNAPSHOT_NOTIFICATIONS`].
fn publish(
    shared: &Arc<Shared>,
    notifications: Vec<ConciergeNotification>,
    changed: Option<WorkspaceId>,
) {
    let mut workspaces = BTreeMap::new();
    if let Some(workspace) = changed {
        workspaces.insert(workspace, None);
    }
    for notice in &notifications {
        workspaces.insert(notice.workspace, Some(notice.message.clone()));
    }
    for (workspace, message) in workspaces {
        shared.live.hub.put_notification(workspace, message);
    }
    super::feed::broadcast(
        shared,
        &ControlUpdate::Notifications {
            notifications: newest(notifications),
        },
    );
}

#[cfg(test)]
mod tests;
