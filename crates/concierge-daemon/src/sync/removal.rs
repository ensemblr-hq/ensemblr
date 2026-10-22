//! Removing a Task for good (ADR 0079, 0095): asking the Sync server to, and
//! dropping this Machine's own copy, whether the user asked here or the
//! server's answer to a pull said another Machine did. And dropping
//! everything of an Account this Machine signed out of (ADR 0097).

use std::time::Duration;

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

/// What a sign-out the user didn't ask for on this Machine keeps: another
/// Machine or the server's operator signed it out, so nobody chose to lose
/// what the server never got.
pub(crate) struct KeepUnsent {
    /// How much of the Account's stream its server holds, as far as this
    /// Machine knows: never more than it does.
    pub(crate) held: u64,
    /// The server's address, for the notice.
    pub(crate) server: String,
}

/// Drops everything of `account`, which this Machine signed out of, or
/// was signed out of (ADR 0097): every Task of it is deleted here and its
/// files go to the trash, as deleting it would, then the store deletes the
/// Account's events and folds what is left. The server keeps its copy; the
/// next sign-in brings it back. Doing it again changes nothing.
///
/// With `keep`, each thing with changes the server never got moves to This
/// Machine only first, and a notice says so: nothing written here is lost.
pub(crate) async fn leave_account(
    registry: &Registry,
    account: AccountId,
    keep: Option<KeepUnsent>,
) {
    let shared = &registry.shared;
    if let Some(keep) = keep {
        keep_unsent(registry, account, keep).await;
    }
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

/// Moves each thing of `account` with changes its server never got to This
/// Machine only, and says so.
async fn keep_unsent(registry: &Registry, account: AccountId, keep: KeepUnsent) {
    let held = keep.held;
    match registry
        .shared
        .store
        .with(move |store| store.keep_unsent(account, held))
        .await
    {
        Ok(kept) if kept.moved.is_empty() && kept.lost.is_empty() => {}
        Ok(kept) => {
            tracing::info!(%account, moved = kept.moved.len(), lost = kept.lost.len(), "kept what a server never got on This Machine only");
            registry
                .shared
                .accounts
                .add_note(kept_sentence(&kept.moved, &kept.lost, &keep.server))
                .await;
        }
        Err(error) => {
            tracing::error!(%error, %account, "couldn't keep what a server never got on This Machine only");
        }
    }
}

/// What the notice says of the things kept on This Machine only, and of
/// those that couldn't be.
fn kept_sentence(moved: &[Thing], lost: &[Thing], server: &str) -> String {
    let they = |things: &[Thing]| {
        if things.len() == 1 {
            "it is"
        } else {
            "they are"
        }
    };
    let mut parts = Vec::new();
    if !moved.is_empty() {
        parts.push(format!(
            "{} had changes that hadn't reached {server}, so {} kept on This Machine only.",
            things(moved),
            they(moved),
        ));
    }
    if !lost.is_empty() {
        parts.push(format!(
            "{} couldn't be kept, because {} shared, so the changes {server} didn't get are lost.",
            things(lost),
            they(lost),
        ));
    }
    parts.join(" ")
}

/// "2 Tasks and 1 Project", say.
fn things(things: &[Thing]) -> String {
    let count = |wanted: fn(&Thing) -> bool| things.iter().filter(|thing| wanted(thing)).count();
    let kinds = [
        (count(|thing| matches!(thing, Thing::Project(_))), "Project"),
        (count(|thing| matches!(thing, Thing::Task(_))), "Task"),
        (
            count(|thing| matches!(thing, Thing::Automation(_))),
            "Automation",
        ),
        (count(|thing| matches!(thing, Thing::Skill(_))), "Skill"),
    ];
    let named: Vec<String> = kinds
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, kind)| {
            if count == 1 {
                format!("1 {kind}")
            } else {
                format!("{count} {kind}s")
            }
        })
        .collect();
    match named.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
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

#[cfg(test)]
mod tests {
    use concierge_store::Thing;
    use uuid::Uuid;

    use super::{kept_sentence, unsent_sentence};

    #[test]
    fn a_sign_out_from_elsewhere_says_what_it_kept_and_what_it_couldnt() {
        let task = |n: u128| Thing::Task(concierge_core::TaskId::from_uuid(Uuid::from_u128(n)));
        let project = Thing::Project(concierge_core::ProjectId::from_uuid(Uuid::from_u128(9)));

        assert_eq!(
            kept_sentence(&[task(1), project, task(2)], &[], "sync.example.com"),
            "1 Project and 2 Tasks had changes that hadn't reached sync.example.com, so they are \
             kept on This Machine only."
        );
        assert_eq!(
            kept_sentence(&[], &[task(3)], "sync.example.com"),
            "1 Task couldn't be kept, because it is shared, so the changes sync.example.com \
             didn't get are lost."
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
