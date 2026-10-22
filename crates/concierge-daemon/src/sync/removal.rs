//! Removing a Task for good (ADR 0079, 0095): asking the Sync server to, and
//! dropping this Machine's own copy, whether the user asked here or the
//! server's answer to a pull said another Machine did.

use concierge_core::TaskId;
use concierge_protocol::{Failure, FailureKind};

use crate::account::explain;
use crate::registry::{Registry, internal};
use crate::storage;
use crate::store::{StoreFailure, StoreHandle};
use crate::sync::{self, files};

/// The meta key that holds the number of the last removal this Machine
/// applied: the server lists only the ones after it. It starts over at each
/// sign-in, since another server numbers its removals by itself.
const CURSOR_KEY: &str = "sync-removed-through";

/// Why a Task that isn't deleted can't be removed from the server.
const NOT_DELETED: &str =
    "Delete the Task first: only a deleted Task can be removed from the server.";

/// Why a Task another Account started can't be removed from the server.
const NOT_STARTED_HERE: &str =
    "Only the Account that started this Task can remove it from the server.";

/// Why a Machine that isn't signed in can't remove a Task from a server.
const NOT_SIGNED_IN: &str =
    "Sign this Machine in to a Sync server in Settings to remove a Task from it.";

/// The number of the last removal this Machine applied, if it applied any
/// since it signed in.
pub(super) async fn cursor(store: &StoreHandle) -> Result<Option<u64>, StoreFailure> {
    Ok(store
        .meta(CURSOR_KEY)
        .await?
        .and_then(|number| number.parse().ok()))
}

/// Forgets the number of the last removal applied, as a sign-in or sign-out
/// does: the next pull lists every removal the server holds for the
/// Account. Applying one again changes nothing.
pub(super) async fn forget_cursor(registry: &Registry) {
    let cleared = registry
        .shared
        .store
        .append_with_meta(Vec::new(), vec![(CURSOR_KEY.to_owned(), String::new())])
        .await;
    if let Err(error) = cleared {
        tracing::error!(%error, "couldn't forget which removals from the Sync server were applied");
    }
}

/// Applies the Tasks a pull's answer lists as removed from the server, then
/// moves the cursor to `through`. Returns whether every one was applied: a
/// Task that couldn't be is logged, the cursor stays, and the next round
/// lists them all again.
pub(super) async fn take_in(
    registry: &Registry,
    removed: &[TaskId],
    through: Option<u64>,
) -> Result<bool, StoreFailure> {
    let mut applied = true;
    for &task in removed {
        if let Err(failure) = drop_task(registry, task).await {
            tracing::warn!(%task, error = %failure.message, "couldn't drop a Task the Sync server removed");
            applied = false;
        }
    }
    let Some(through) = through else {
        tracing::warn!("the Sync server listed removed Tasks without saying how far they go");
        return Ok(false);
    };
    if applied {
        registry
            .shared
            .store
            .append_with_meta(
                Vec::new(),
                vec![(CURSOR_KEY.to_owned(), through.to_string())],
            )
            .await?;
    }
    Ok(applied)
}

/// Drops this Machine's copy of `task`, which the Sync server removed for
/// good: a live Task is deleted first, as the user deleting it would, which
/// stops its Harness. Its Scratch and its Claude Code, Codex or Pi files go
/// to the trash (ADR 0051), and then its events become tombstones. Doing it
/// again, or for a Task this Machine never knew, changes nothing.
async fn drop_task(registry: &Registry, task: TaskId) -> Result<(), Failure> {
    let (live, deleted) = registry
        .shared
        .store
        .read(move |reader| {
            Ok((
                reader.task(task)?.is_some(),
                reader
                    .deleted_tasks()?
                    .iter()
                    .any(|gone| gone.task.id() == task),
            ))
        })
        .await
        .map_err(|error| internal(&error))?;
    if live {
        registry.delete_task(task, Vec::new()).await?;
    } else if deleted {
        // A pass over the Scratch finishes first, and none that starts
        // after finds the Task.
        let _files = registry.shared.files.lock_task(task).await;
        storage::trash_deleted_task(registry, task, Vec::new()).await;
        files::forget_task(&registry.shared, task).await;
    }
    registry
        .shared
        .store
        .remove_task(task)
        .await
        .map_err(|error| internal(&error))
}

/// Removes the deleted Task `task` from the Sync server for good, and then
/// from this Machine (ADR 0095). The other Machines of the Account hear of
/// it at their next pull.
pub(crate) async fn remove_from_server(registry: &Registry, task: TaskId) -> Result<(), Failure> {
    let deleted = registry
        .shared
        .store
        .read(move |reader| {
            Ok(reader
                .deleted_tasks()?
                .into_iter()
                .find(|gone| gone.task.id() == task))
        })
        .await
        .map_err(|error| internal(&error))?;
    let Some(deleted) = deleted else {
        return Err(Failure::new(FailureKind::InvalidRequest, NOT_DELETED));
    };
    if deleted.shared_with_this_account {
        return Err(Failure::new(FailureKind::InvalidRequest, NOT_STARTED_HERE));
    }
    let Some(server) = sync::session(&registry.shared).await else {
        return Err(Failure::new(FailureKind::SyncServer, NOT_SIGNED_IN));
    };
    server
        .client
        .remove_task(&server.token, task)
        .await
        .map_err(|error| {
            Failure::new(
                FailureKind::SyncServer,
                explain(&error, server.client.address()),
            )
        })?;
    drop_task(registry, task).await
}
