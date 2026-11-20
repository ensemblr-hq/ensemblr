//! Removing a Task for good (ADR 0079, 0095): asking the Sync server to, and
//! dropping this Machine's own copy, whether the user asked here or the
//! server's answer to a pull said another Machine did. And dropping
//! everything of an Account this Machine signed out of (ADR 0097).

use std::time::Duration;

use concierge_core::{AccountChoice, AccountId, MachineId, TaskId};
use concierge_protocol::{Failure, FailureKind};
use concierge_store::Thing;
use ensemblr_sync::wire::Removed;
use uuid::Uuid;

use crate::account::explain;
use crate::registry::{Registry, internal};
use crate::storage;
use crate::store::{StoreFailure, StoreHandle};
use crate::sync::{self, DIVERGED_KEY, HELD_KEY, account_key, files};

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

/// How long a sign-out waits for a round that sends the Account's server
/// what it doesn't hold yet.
const SEND_BEFORE_LEAVING: Duration = Duration::from_secs(15);

/// Refuses to sign this Machine out of `account` while its server doesn't
/// hold all of the Account's stream. Signing out deletes the stream here
/// (ADR 0097), so what wasn't sent would be lost for good. A round runs
/// first to send it. A sign-out on this Machine only skips this check:
/// the user chose to lose what wasn't sent.
///
/// A locked Account sends nothing until it is unlocked, and its sign-out
/// answers for itself. A diverged one never sends again, and signing out is
/// how it starts over, so waiting would change nothing.
pub(crate) async fn refuse_unsent(registry: &Registry, account: AccountId) -> Result<(), Failure> {
    let locked = registry
        .shared
        .accounts
        .get(account)
        .is_none_or(|known| known.keys().is_none());
    let diverged = registry
        .shared
        .store
        .meta(&account_key(DIVERGED_KEY, account))
        .await
        .map_err(|error| internal(&error))?
        .is_some();
    if locked || diverged {
        return Ok(());
    }
    let hub = &registry.shared.sync;
    hub.catch_up(account, SEND_BEFORE_LEAVING).await;
    let standing = hub.lane(account).map(|lane| lane.standing());
    let held = standing.map_or(0, |standing| standing.held);
    // Without an answer from the server since the daemon started, `held`
    // is a floor, not what the server holds.
    let known = standing.is_some_and(|standing| standing.last_synced.is_some() || held > 0);
    let unsent = registry
        .shared
        .store
        .read(move |reader| reader.unsent(account, held))
        .await
        .map_err(|error| internal(&error))?;
    if unsent == 0 {
        return Ok(());
    }
    let server = registry.shared.accounts.get(account).map_or_else(
        || "the Sync server".to_owned(),
        |account| account.client().address().to_string(),
    );
    tracing::info!(%account, unsent, known, "refused a sign-out that would lose unsent changes");
    Err(Failure::new(
        FailureKind::SyncServer,
        unsent_sentence(unsent, known, &server),
    ))
}

/// Why a sign-out was refused: how many changes would be lost.
fn unsent_sentence(unsent: u64, known: bool, server: &str) -> String {
    let changes = if unsent == 1 { "change" } else { "changes" };
    let (count, have) = match (known, unsent) {
        (true, 1) => ("1".to_owned(), "hasn't"),
        (true, _) => (unsent.to_string(), "haven't"),
        (false, _) => (format!("Up to {unsent}"), "may not have"),
    };
    format!(
        "{count} {changes} made on this Machine {have} reached {server} yet, and signing out \
         would lose them for good. Wait until this Machine syncs, or sign out on this Machine \
         only."
    )
}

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

/// The removals a pull's answer lists, each with how far it reaches: as
/// [`Pulled::removals`](ensemblr_sync::wire::Pulled::removals) says, or
/// from a server that doesn't say, each reaching every event of its scope.
pub(super) fn listed(removals: Vec<Removed>, removed: &[Uuid]) -> Vec<Removed> {
    if removals.is_empty() {
        removed
            .iter()
            .map(|&scope| Removed {
                scope,
                through: None,
            })
            .collect()
    } else {
        removals
    }
}

/// Applies the scopes a pull's answer lists as removed from `account`'s
/// server, then moves the cursor to `through`. Returns whether every one
/// was applied: a scope that couldn't be is logged, the cursor stays, and
/// the next round lists them all again.
///
/// While the server holds this Machine's stream of `account` only up to
/// `yours`, and a move's copies come after, none is applied: one of these
/// removals may be what the copies take back, and the server says how far
/// it reaches once it holds them (ADR 0133).
pub(super) async fn take_in(
    registry: &Registry,
    account: AccountId,
    removed: &[Removed],
    (through, yours): (Option<u64>, u64),
) -> Result<bool, StoreFailure> {
    let moving_in = registry
        .shared
        .store
        .read(move |reader| reader.moving_in(account, yours))
        .await?;
    if moving_in {
        tracing::debug!(%account, "removals wait until the server holds what moved in");
        return Ok(false);
    }
    let mut applied = true;
    for removal in removed {
        let scope = removal.scope;
        let reach = removal.through.as_ref().map(|through| {
            through
                .iter()
                .map(|held| (held.machine, held.sequence))
                .collect::<Vec<_>>()
        });
        if let Err(failure) = drop_scope(registry, account, scope, reach).await {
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
/// Task of is such a thing. A removal the thing came back from reaches only
/// the events up to `reach`, and leaves the thing and its files (ADR 0133).
async fn drop_scope(
    registry: &Registry,
    account: AccountId,
    scope: Uuid,
    reach: Option<Vec<(MachineId, u64)>>,
) -> Result<(), Failure> {
    let task = TaskId::from_uuid(scope);
    let is_task = registry
        .shared
        .store
        .read(move |reader| Ok(reader.home(&Thing::Task(task))?.is_some()))
        .await
        .map_err(|error| internal(&error))?;
    if let Some(reach) = reach {
        return take_back(registry, account, scope, is_task, reach).await;
    }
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

/// Applies a removal of `scope` from `account` that a move took back
/// (ADR 0133): the events of it up to `reach` become tombstones, so the
/// copy that came back stands alone, and whoever shows the thing reads it
/// again.
async fn take_back(
    registry: &Registry,
    account: AccountId,
    scope: Uuid,
    is_task: bool,
    reach: Vec<(MachineId, u64)>,
) -> Result<(), Failure> {
    let shared = &registry.shared;
    let session = super::session(shared, account);
    let skill_scope = move |name: &str| {
        session
            .as_ref()
            .map_or_else(Uuid::nil, |session| session.skill_scope(name))
    };
    let task = TaskId::from_uuid(scope);
    shared
        .store
        .with(move |store| {
            if is_task {
                store.remove_task_from_through(task, account, &reach)?;
            } else {
                store.remove_scope_from_through(scope, account, &skill_scope, &reach)?;
            }
            Ok(())
        })
        .await
        .map_err(|error| internal(&error))?;
    if is_task {
        registry.remote_events(task, Vec::new(), true).await;
    } else {
        shared.publish_projects();
        shared.publish_automations();
    }
    Ok(())
}

/// Drops this Machine's copy of `task`, which `account`'s Sync server
/// removed for good: a live Task is deleted first, as the user deleting it
/// would, which stops its Harness. Its Scratch and its Claude Code, Codex or
/// Pi files go to the trash (ADR 0051), and then the events of it the
/// Account's Machines wrote become tombstones. A Task that moved to
/// another Account before the removal came, here or on another Machine,
/// keeps its files: the store copies what this Machine wrote of it into
/// that Account first. Doing it again, or for a Task this Machine never
/// knew, changes nothing.
async fn drop_task(registry: &Registry, account: AccountId, task: TaskId) -> Result<(), Failure> {
    let home = registry.shared.store.home_now(&Thing::Task(task));
    if home == AccountChoice::Account(account) && !held_beyond(registry, account, task).await? {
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

/// Whether the log holds `task` through another Account than `account`,
/// or on This Machine only, too.
async fn held_beyond(
    registry: &Registry,
    account: AccountId,
    task: TaskId,
) -> Result<bool, Failure> {
    registry
        .shared
        .store
        .read(move |reader| reader.held_beyond(&Thing::Task(task), account))
        .await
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

/// Drops everything of `account`, which the user signed this Machine out
/// of here, or removed from this Machine after another Machine signed it
/// out (ADR 0097): every Task of it is deleted here and its files go to the
/// trash, as deleting it would, then the store deletes the Account's events
/// and folds what is left. The server keeps its copy; the next sign-in
/// brings it back. Doing it again changes nothing.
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
                let thing = Thing::Task(task);
                if reader.home(&thing)? == Some(choice) && !reader.held_beyond(&thing, account)? {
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
    let meta = [DIVERGED_KEY, CURSOR_KEY, HELD_KEY]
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

/// Removes `account`, which another Machine or the server's operator
/// signed this Machine out of, from this Machine (ADR 0097). Without
/// `force` it is refused while changes made here never reached the server,
/// saying how many. Then the Account leaves `accounts.json` and everything
/// of it goes, as a sign-out here does.
///
/// # Errors
///
/// A [`Failure`] that says how many changes would be lost, or that the
/// store can't be read.
pub(crate) async fn remove_away(
    registry: &Registry,
    account: AccountId,
    force: bool,
) -> Result<(), Failure> {
    let shared = &registry.shared;
    if !force {
        // The mark and the stream it counts from are read together: a
        // takeover between them would pair the old mark with the new stream.
        let key = account_key(HELD_KEY, account);
        let (held, unsent) = shared
            .store
            .read(move |reader| {
                reader.snapshot(|reader| {
                    let held = reader.meta(&key)?.and_then(|held| held.parse::<u64>().ok());
                    Ok((held, reader.unsent(account, held.unwrap_or(0))?))
                })
            })
            .await
            .map_err(|error| internal(&error))?;
        if unsent > 0 {
            let server = shared
                .accounts
                .away_server(account)
                .unwrap_or_else(|| "the Sync server".to_owned());
            return Err(Failure::new(
                FailureKind::SyncServer,
                away_sentence(unsent, held.is_some(), &server),
            ));
        }
    }
    if shared.accounts.remove_away(account).await {
        leave_account(registry, account).await;
        super::engine::forget_leaving(registry, account).await;
    }
    Ok(())
}

/// Why removing an Account signed out elsewhere was refused: how many
/// changes it would lose.
fn away_sentence(unsent: u64, known: bool, server: &str) -> String {
    let changes = if unsent == 1 { "change" } else { "changes" };
    let (count, reached) = if known {
        (unsent.to_string(), "never reached")
    } else {
        (format!("Up to {unsent}"), "may not have reached")
    };
    format!(
        "{count} {changes} made on this Machine {reached} {server}, and removing the Account here \
         loses them for good. Sign in again to send them, or remove it anyway."
    )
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
        .remove_task(&server.token, task.uuid())
        .await
        .map_err(|error| {
            Failure::new(
                FailureKind::SyncServer,
                explain(&error, server.client.address()),
            )
        })?;
    drop_task(registry, server.account, task).await
}

#[cfg(test)]
mod tests {
    use super::{away_sentence, unsent_sentence};

    #[test]
    fn removing_an_account_signed_out_elsewhere_says_what_it_would_lose() {
        assert_eq!(
            away_sentence(2, true, "sync.example.com"),
            "2 changes made on this Machine never reached sync.example.com, and removing the \
             Account here loses them for good. Sign in again to send them, or remove it anyway."
        );
        assert!(
            away_sentence(1, false, "s").starts_with("Up to 1 change made on this Machine may not")
        );
    }

    #[test]
    fn a_refused_sign_out_says_how_many_changes_it_would_lose() {
        assert_eq!(
            unsent_sentence(3, true, "https://sync.example.com"),
            "3 changes made on this Machine haven't reached https://sync.example.com yet, and \
             signing out would lose them for good. Wait until this Machine syncs, or sign out on \
             this Machine only."
        );
        assert!(unsent_sentence(1, true, "s").starts_with("1 change made on this Machine hasn't"));
        assert!(unsent_sentence(5, false, "s").starts_with("Up to 5 changes"));
    }
}
