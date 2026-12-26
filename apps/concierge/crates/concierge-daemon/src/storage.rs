//! What Concierge and its Tasks keep on disk, deleted Tasks included, and
//! moving it to the trash when the user asks (ADR 0051): Settings' Storage
//! section and `concierge storage`.
//!
//! - `inventory` reads what the history knows: every Task, live and
//!   deleted, with its Outputs, and every Project.
//! - `scan` measures it on disk and finds the orphans.
//! - `guard` and `trash` move a path only when the daemon's own scan lists
//!   it as removable, inside the folders it may be moved from, reached
//!   without a link; and only to the trash, never unlinked.
//!
//! A Task below Full access can't ask for any of it: its sandbox doesn't
//! show the daemon's socket (ADR 0036).

mod guard;
mod inventory;
pub(crate) mod measure;
mod scan;
mod trash;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use concierge_core::{AccountChoice, OutputChange, TaskId};
use concierge_protocol::{
    Failure, FailureKind, StorageItemKind, StorageReport, TaskStorage, TrashOutcome, TrashRefusal,
};
use concierge_store::Thing;
use tokio::task::spawn_blocking;

use crate::layout::Layout;
use crate::registry::{Registry, internal, unknown_task};
use crate::sync::files;
use ensemblr_base::describe;
use inventory::Inventory;
use scan::Scan;

/// Everything Concierge keeps on disk, measured now, as Storage lists it.
pub(crate) async fn report(registry: &Registry) -> Result<StorageReport, Failure> {
    let inventory = inventory(registry, None).await?;
    let layout = registry.shared.layout.clone();
    let mut report = blocking(move || scan::everything(&inventory, &layout).listed()).await?;
    mark_server(registry, &mut report).await;
    Ok(report)
}

/// Says which Sync server this Machine signed in to first, and which deleted
/// Tasks Storage offers to remove from their server: those of an Account
/// this Machine is signed in to that the Account started, since only the
/// Account that started a Task may remove it (ADR 0095, 0097).
async fn mark_server(registry: &Registry, report: &mut StorageReport) {
    let accounts = registry.shared.accounts.all();
    report.sync_server = accounts
        .first()
        .map(|account| account.client().address().to_string());
    if report.sync_server.is_none() {
        return;
    }
    let signed_in: HashSet<AccountChoice> = accounts
        .iter()
        .map(|account| AccountChoice::Account(account.id))
        .collect();
    let started_here: HashSet<TaskId> = match registry
        .shared
        .store
        .read(move |reader| {
            let mut started = HashSet::new();
            for gone in reader.deleted_tasks()? {
                let task = gone.task.id();
                let home = reader.home(&Thing::Task(task))?;
                if !gone.shared_with_this_account
                    && home.is_some_and(|home| signed_in.contains(&home))
                {
                    started.insert(task);
                }
            }
            Ok(started)
        })
        .await
    {
        Ok(started_here) => started_here,
        Err(error) => {
            // Storage still lists the files; it just offers no removal.
            tracing::warn!(%error, "couldn't tell which deleted Tasks this Account started");
            return;
        }
    };
    for task in &mut report.tasks {
        task.removable_from_server = task.deleted.is_some() && started_here.contains(&task.id);
    }
}

/// `task`'s files on disk, live or deleted.
pub(crate) async fn task_storage(
    registry: &Registry,
    task: TaskId,
) -> Result<TaskStorage, Failure> {
    let inventory = inventory(registry, Some(task)).await?;
    let layout = registry.shared.layout.clone();
    blocking(move || scan::one(&inventory, &layout, task))
        .await?
        .and_then(|scan| scan.report.tasks.into_iter().next())
        .ok_or_else(|| unknown_task(task))
}

/// Moves `paths` to the trash, each only if a scan made now lists it as
/// removable, and measures again afterwards.
pub(crate) async fn trash(
    registry: &Registry,
    paths: Vec<PathBuf>,
) -> Result<TrashOutcome, Failure> {
    let _one_at_a_time = registry.shared.storage.lock().await;
    let inventory = inventory(registry, None).await?;
    let layout = registry.shared.layout.clone();
    let mut outcome = blocking(move || {
        let before = scan::everything(&inventory, &layout);
        let moved = move_all(&before, &paths, &layout);
        let after = scan::everything(&inventory, &layout);
        tracing::info!(
            trashed = moved.trashed.len(),
            refused = moved.refused.len(),
            freed = moved.freed,
            "moved files to the trash"
        );
        TrashOutcome {
            report: after.listed(),
            ..moved
        }
    })
    .await?;
    mark_server(registry, &mut outcome.report).await;
    Ok(outcome)
}

/// Removes the pictures fetched for `task`'s answers, as `registry` lays
/// them out. One that can't be removed is logged, under the registry's target,
/// which a log filter may name.
async fn remove_media_cache(registry: &Registry, task: TaskId) {
    let cache = registry.shared.layout.media_cache(task);
    if let Err(error) = tokio::fs::remove_dir_all(&cache).await
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(target: "concierge_daemon::registry", %error, path = %cache.display(), "couldn't remove a deleted Task's picture cache");
    }
}

/// Moves what goes with the deleted Task `task` to the trash: its Scratch
/// and its Claude Code, Codex or Pi files, and those of `outputs` that are
/// files it created outside the Scratch. A file it only changed was the user's
/// before, so it never goes this way. What can't be moved stays, listed in
/// Storage. The pictures its answers named, fetched for it and fetched
/// again if ever needed, are a cache and are removed outright.
///
/// `registry` owns the Task's places.
pub(crate) async fn trash_deleted_task(registry: &Registry, task: TaskId, outputs: Vec<PathBuf>) {
    remove_media_cache(registry, task).await;
    let _one_at_a_time = registry.shared.storage.lock().await;
    let inventory = match inventory(registry, Some(task)).await {
        Ok(inventory) => inventory,
        Err(failure) => {
            tracing::warn!(%task, error = %failure.message, "couldn't read a deleted Task's files");
            return;
        }
    };
    let layout = registry.shared.layout.clone();
    let moved = blocking(move || {
        let scan = scan::one(&inventory, &layout, task)?;
        let picked: HashSet<&Path> = outputs.iter().map(PathBuf::as_path).collect();
        let paths: Vec<PathBuf> = scan
            .report
            .tasks
            .iter()
            .flat_map(|storage| &storage.items)
            .filter(|item| {
                item.cleanup
                    || matches!(
                        item.kind,
                        StorageItemKind::Output {
                            change: OutputChange::Created,
                            in_scratch: false,
                        }
                    ) && picked.contains(item.path.as_path())
            })
            .map(|item| item.path.clone())
            .collect();
        Some(move_all(&scan, &paths, &layout))
    })
    .await;
    match moved {
        Ok(Some(moved)) => {
            for refusal in &moved.refused {
                tracing::warn!(%task, path = %refusal.path.display(), reason = %refusal.reason, "kept a deleted Task's file");
            }
            tracing::info!(%task, trashed = moved.trashed.len(), freed = moved.freed, "moved a deleted Task's files to the trash");
        }
        Ok(None) => tracing::warn!(%task, "a deleted Task wasn't in the history"),
        Err(failure) => {
            tracing::warn!(%task, error = %failure.message, "couldn't move a deleted Task's files");
        }
    }
}

/// What the history knows, `only` one Task's Outputs when it names one,
/// with the warm spare's Task.
async fn inventory(registry: &Registry, only: Option<TaskId>) -> Result<Inventory, Failure> {
    let mut inventory = registry
        .shared
        .store
        .read(move |reader| Inventory::read(reader, only))
        .await
        .map_err(|error| internal(&error))?;
    inventory.reserved = registry.reserved_tasks();
    inventory.codex_home = files::codex_home(&registry.shared);
    inventory.pi_home = files::pi_home(&registry.shared);
    Ok(inventory)
}

/// Moves each of `paths` that `scan` lists as removable to the trash,
/// parents before what is in them. The report of the result is `scan`'s;
/// the caller measures again.
fn move_all(scan: &Scan, paths: &[PathBuf], layout: &Layout) -> TrashOutcome {
    let mut seen = HashSet::new();
    let mut ordered: Vec<&PathBuf> = paths.iter().filter(|path| seen.insert(*path)).collect();
    ordered.sort_by_key(|path| path.components().count());
    let mut outcome = TrashOutcome {
        trashed: Vec::new(),
        freed: 0,
        refused: Vec::new(),
        report: scan.report.clone(),
    };
    for path in ordered {
        if !guard::is_plain(path) {
            outcome.refused.push(TrashRefusal {
                path: path.clone(),
                reason: "Its path isn't a plain absolute path.".to_owned(),
            });
            continue;
        }
        if outcome.trashed.iter().any(|gone| path.starts_with(gone)) {
            // It went with the folder it is in.
            outcome.trashed.push(path.clone());
            continue;
        }
        let refused = |reason: String| TrashRefusal {
            path: path.clone(),
            reason,
        };
        let Some(removable) = scan.removable.get(path) else {
            outcome
                .refused
                .push(refused(why_not(&scan.report, path).to_owned()));
            continue;
        };
        if let Some(reason) = guard::refusal(path, &removable.roots) {
            outcome.refused.push(refused(reason.to_owned()));
            continue;
        }
        match trash::move_to_trash(path, layout.trash()) {
            Ok(_) => {
                outcome.trashed.push(path.clone());
                outcome.freed = outcome.freed.saturating_add(removable.size);
            }
            Err(error) => outcome.refused.push(refused(format!(
                "Couldn't move it to the trash. ({})",
                describe(&error)
            ))),
        }
    }
    outcome
}

/// Why `path`, which `report` doesn't list as removable, stays.
fn why_not(report: &StorageReport, path: &Path) -> &'static str {
    let listed = report
        .tasks
        .iter()
        .flat_map(|task| task.items.iter().map(move |item| (Some(task), item)))
        .chain(report.orphans.iter().map(|item| (None, item)))
        .find(|(_, item)| item.path == path);
    match listed {
        None => "Concierge didn't record it, so it stays.",
        Some((_, item)) if !item.exists => "It is already gone.",
        Some((_, item)) if matches!(item.kind, StorageItemKind::Output { .. }) => {
            "It is outside the folders Concierge may clean up."
        }
        Some((Some(task), _)) if task.deleted.is_none() => {
            "Its Task still uses it; it goes when the Task is deleted."
        }
        Some(_) => "Concierge may not move it to the trash.",
    }
}

/// Runs `work` off the async threads.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Failure> {
    spawn_blocking(work).await.map_err(|error| {
        Failure::new(
            FailureKind::Internal,
            format!("Couldn't measure the files. Try again. ({error})"),
        )
    })
}
