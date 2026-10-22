//! Removing a Task for good (ADR 0079, 0095): asking the Sync server to, and
//! dropping this Machine's own copy, whether the user asked here or the
//! server's answer to a pull said another Machine did. And dropping
//! everything of an Account this Machine signed out of (ADR 0097).

use concierge_core::{AccountChoice, AccountId, TaskId};
use concierge_protocol::{Failure, FailureKind};
use concierge_store::Thing;
use uuid::Uuid;

use crate::account::explain;
use crate::registry::{Registry, internal};
use crate::storage;
use crate::store::{StoreFailure, StoreHandle};
use crate::sync::{self, DIVERGED_KEY, account_key, files};

/// The meta key, one per Account ([`account_key`]), that holds the number
/// of the last removal this Machine applied: the server lists only the
/// ones after it. It starts over at each sign-in, since the Account gets a
/// new stream then.
pub(crate) const CURSOR_KEY: &str = "sync-removed-through";

/// Why a Task that isn't deleted can't be removed from the server.
const NOT_DELETED: &str =
    "Delete the Task first: only a deleted Task can be removed from the server.";

/// Why a Task another Account started can't be removed from the server.
const NOT_STARTED_HERE: &str =
    "Only the Account that started this Task can remove it from the server.";

/// Why a Task that lives on This Machine only, or in an Account this
/// Machine isn't signed in to, can't be removed from a server.
const NOT_SIGNED_IN: &str =
    "Sign this Machine in to a Sync server in Settings to remove a Task from it.";

/// The number of the last removal from `account`'s server this Machine
/// applied, if it applied any since it signed in.
pub(super) async fn cursor(
    store: &StoreHandle,
    account: AccountId,
) -> Result<Option<u64>, StoreFailure> {
    Ok(store
        .meta(&account_key(CURSOR_KEY, account))
        .await?
        .and_then(|number| number.parse().ok()))
}

/// Forgets the number of the last removal applied from `account`'s server,
/// as a sign-in or sign-out does: the next pull lists every removal the
/// server holds for the Account. Applying one again changes nothing.
pub(super) async fn forget_cursor(registry: &Registry, account: AccountId) {
    let cleared = registry
        .shared
        .store
        .append_with_meta(
            Vec::new(),
            vec![(account_key(CURSOR_KEY, account), String::new())],
        )
        .await;
    if let Err(error) = cleared {
        tracing::error!(%error, "couldn't forget which removals from the Sync server were applied");
    }
}

/// Applies the scopes a pull's answer lists as removed from `account`'s
/// server, then moves the cursor to `through`. Returns whether every one
/// was applied: a scope that couldn't be is logged, the cursor stays, and
/// the next round lists them all again.
pub(super) async fn take_in(
    registry: &Registry,
    account: AccountId,
    removed: &[Uuid],
    through: Option<u64>,
) -> Result<bool, StoreFailure> {
    let mut applied = true;
    for &scope in removed {
        if let Err(failure) = drop_scope(registry, account, scope).await {
            tracing::warn!(%scope, error = %failure.message, "couldn't drop what the Sync server removed");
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
                vec![(account_key(CURSOR_KEY, account), through.to_string())],
            )
            .await?;
    }
    Ok(applied)
}

/// Drops what this Machine holds of `scope`, which `account`'s Sync server
/// removed for good: a Task as [`drop_task`] does, any other thing (a
/// Project, an Automation or a Skill) by turning the events about it that
/// the Account's Machines wrote into tombstones. A scope the log holds no
/// Task of is such a thing.
async fn drop_scope(registry: &Registry, account: AccountId, scope: Uuid) -> Result<(), Failure> {
    let task = TaskId::from_uuid(scope);
    let is_task = registry
        .shared
        .store
        .read(move |reader| Ok(reader.home(&Thing::Task(task))?.is_some()))
        .await
        .map_err(|error| internal(&error))?;
    if is_task {
        return drop_task(registry, account, task).await;
    }
    let session = super::session(&registry.shared, account);
    let skill_scope = move |name: &str| {
        session
            .as_ref()
            .map_or_else(Uuid::nil, |session| session.skill_scope(name))
    };
    registry
        .shared
        .store
        .with(move |store| store.remove_scope_from(scope, account, &skill_scope))
        .await
        .map_err(|error| internal(&error))
}

/// Drops this Machine's copy of `task`, which `account`'s Sync server
/// removed for good: a live Task is deleted first, as the user deleting it
/// would, which stops its Harness. Its Scratch and its Claude Code, Codex or
/// Pi files go to the trash (ADR 0051), and then the events of it the
/// Account's Machines wrote become tombstones. A Task that moved to
/// another Account before the removal came keeps its files. Doing it again,
/// or for a Task this Machine never knew, changes nothing.
async fn drop_task(registry: &Registry, account: AccountId, task: TaskId) -> Result<(), Failure> {
    let home = registry.shared.store.home_now(&Thing::Task(task));
    if home == AccountChoice::Account(account) {
        drop_files(registry, task).await?;
    }
    registry
        .shared
        .store
        .remove_task_from(task, account)
        .await
        .map(|_still_here| ())
        .map_err(|error| internal(&error))
}

/// Deletes `task` here if it is live, which stops its Harness, and moves
/// its Scratch and its Claude Code, Codex or Pi files to the trash
/// (ADR 0051). Its events stay.
async fn drop_files(registry: &Registry, task: TaskId) -> Result<(), Failure> {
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
    Ok(())
}

/// Drops everything of `account`, which this Machine signed out of, or
/// was signed out of (ADR 0097): every Task of it is deleted here and its
/// files go to the trash, as deleting it would, then the store deletes the
/// Account's events and folds what is left. The server keeps its copy; the
/// next sign-in brings it back. Doing it again changes nothing.
pub(crate) async fn leave_account(registry: &Registry, account: AccountId) {
    let shared = &registry.shared;
    let choice = AccountChoice::Account(account);
    let tasks = shared
        .store
        .read(move |reader| {
            let mut tasks: Vec<TaskId> = reader
                .tasks()?
                .iter()
                .map(|summary| summary.task.id())
                .collect();
            tasks.extend(reader.deleted_tasks()?.iter().map(|gone| gone.task.id()));
            let mut theirs = Vec::new();
            for task in tasks {
                if reader.home(&Thing::Task(task))? == Some(choice) {
                    theirs.push(task);
                }
            }
            Ok(theirs)
        })
        .await;
    let tasks = tasks.unwrap_or_else(|error| {
        tracing::error!(%error, %account, "couldn't read the Tasks of an Account this Machine left");
        Vec::new()
    });
    for &task in &tasks {
        if let Err(failure) = drop_files(registry, task).await {
            tracing::warn!(%task, error = %failure.message, "couldn't move the files of a Task of an Account this Machine left to the trash");
        }
    }
    match shared.store.forget_account(account).await {
        Ok(gone) => {
            tracing::info!(%account, tasks = gone.len(), "dropped what an Account this Machine left held here");
            for task in gone {
                if let Some(handle) = registry.running(task).await {
                    handle.stop().await;
                }
                shared.publish_deleted(task);
            }
        }
        Err(error) => {
            tracing::error!(%error, %account, "couldn't drop the events of an Account this Machine left");
        }
    }
    let meta = [DIVERGED_KEY, CURSOR_KEY]
        .into_iter()
        .map(|key| (account_key(key, account), String::new()))
        .collect();
    if let Err(error) = shared.store.append_with_meta(Vec::new(), meta).await {
        tracing::warn!(%error, %account, "couldn't forget the sync notes of an Account this Machine left");
    }
    shared.publish_projects();
    shared.triggers.reload(None).await;
    shared.publish_automations();
    // Logged there; the next write or start tries again.
    let _ = crate::skills::write_out(shared).await;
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
    let Some(server) = sync::session_for(&registry.shared, &Thing::Task(task)) else {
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
    drop_task(registry, server.account, task).await
}
