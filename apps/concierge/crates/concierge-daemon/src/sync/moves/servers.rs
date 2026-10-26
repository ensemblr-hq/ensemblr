//! A move's work on the servers (ADR 0097): bringing the files it names to
//! the new Account's server, and removing what moved from the first one.

use std::collections::BTreeSet;
use std::sync::Arc;

use concierge_core::{ProjectId, TaskId};
use concierge_event::{BlobHash, BlobRef, FileContent};
use concierge_store::{Reader, StoreError, Thing};
use ensemblr_sync::client::SyncError;
use ensemblr_sync::wire::{BlobList, ErrorKind};

use super::Pending;
use crate::registry::{Registry, Shared};
use crate::sync::{ServerSession, files};

/// How many hashes one question about missing blobs holds.
const MISSING_BATCH: usize = 500;

/// Copies the blobs the files of `pending`'s Tasks and Projects name, as
/// the log has them now, from `source` to `target`, where it lacks them.
/// They go as the bytes `source` holds, never read or changed here. A blob
/// `source` doesn't have, such as a file over its limit, is left out.
pub(super) async fn copy_blobs(
    shared: &Shared,
    source: &ServerSession,
    target: &ServerSession,
    pending: &Pending,
) -> Result<(), String> {
    let (tasks, projects) = (pending.tasks(), pending.projects());
    let hashes = shared
        .store
        .read(move |reader| hashes_of(reader, &tasks, &projects))
        .await
        .map_err(|error| error.to_string())?;
    let directory = shared.layout.data().join("moving");
    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(|error| format!("couldn't make {}: {error}", directory.display()))?;
    let hashes: Vec<BlobHash> = hashes.into_iter().collect();
    for batch in hashes.chunks(MISSING_BATCH) {
        let asked = BlobList {
            hashes: batch.to_vec(),
        };
        let missing = target
            .client
            .missing_blobs(&target.token, &asked)
            .await
            .map_err(|error| error.to_string())?;
        for hash in missing.hashes {
            let path = directory.join(hash.to_string());
            let copied = copy_one(source, target, &hash, &path).await;
            // The copy is done with either way.
            let _ = tokio::fs::remove_file(&path).await;
            copied.map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Copies the blob `hash` from `source` to `target` through `path`.
async fn copy_one(
    source: &ServerSession,
    target: &ServerSession,
    hash: &BlobHash,
    path: &std::path::Path,
) -> Result<(), SyncError> {
    match source.client.get_blob(&source.token, hash, path).await {
        Ok(()) => {}
        Err(error) if matches!(error.kind(), Some(ErrorKind::NotFound)) => {
            tracing::warn!(%hash, "the first server doesn't hold a blob a moved file names; it stays behind");
            return Ok(());
        }
        Err(error) => return Err(error),
    }
    target.client.put_blob(&target.token, hash, path).await
}

/// The names of the blobs the files of `tasks` and `projects` name now
/// (ADR 0098): each Task's Scratch and transcript, each Project's
/// Instructions and Memory and the versions a merge of them starts from.
/// They stay encrypted with the first Account's keys, which the moved
/// events carry.
fn hashes_of(
    reader: &Reader,
    tasks: &[TaskId],
    projects: &[ProjectId],
) -> Result<BTreeSet<BlobHash>, StoreError> {
    let mut hashes = BTreeSet::new();
    let mut add = |blob: Option<BlobRef>| {
        hashes.extend(blob.and_then(|blob| blob.seal).map(|seal| seal.name));
    };
    for &task in tasks {
        for entry in reader.scratch_files(task)? {
            if let FileContent::Stored(blob) = entry.content {
                add(Some(blob));
            }
        }
        if let Some(session) = reader.session_parts(task)? {
            session.parts.into_iter().for_each(|part| add(Some(part)));
        }
    }
    for &project in projects {
        for entry in reader.project_files(project)? {
            if let FileContent::Stored(blob) = entry.content {
                add(Some(blob));
            }
            if let Some(base) = entry.base {
                add(reader.project_blob(project, &base)?);
            }
        }
    }
    Ok(hashes)
}

/// Sends up the files of `pending`'s Tasks and Projects, which lived on
/// This Machine only, so no server holds them: what a turn's end sends for
/// a Task, and a Project's Instructions and Memory.
pub(super) async fn send_up(registry: &Registry, pending: &Pending) -> Result<(), String> {
    let shared: &Arc<Shared> = &registry.shared;
    for task in pending.tasks() {
        let summary = shared
            .store
            .read(move |reader| reader.task(task))
            .await
            .map_err(|error| error.to_string())?;
        // A deleted Task has no Scratch left to send.
        if let Some(summary) = summary {
            files::send_up(shared, &summary.task).await?;
        }
    }
    for project in pending.projects() {
        let read = shared
            .store
            .read(move |reader| reader.project(project))
            .await
            .map_err(|error| error.to_string())?;
        if let Some(project) = read {
            files::send_up_project(shared, &project).await?;
        }
    }
    Ok(())
}

/// Asks `server` to remove `things` for good, as ADR 0079 removes a Task:
/// what moved from its Account to another, or to This Machine only
/// (ADR 0097). A Task the server says another Account started stays
/// there, which is logged: a move never carries one.
///
/// # Errors
///
/// The [`SyncError`] when the server can't be reached or refuses for
/// another reason; asking again later is safe.
pub(crate) async fn remove_things(
    server: &ServerSession,
    things: &[Thing],
) -> Result<(), SyncError> {
    let mut scopes = Vec::new();
    for thing in things {
        match thing {
            Thing::Task(task) => {
                match server.client.remove_task(&server.token, task.uuid()).await {
                    Ok(()) => {}
                    Err(error) if matches!(error.kind(), Some(ErrorKind::NotAllowed)) => {
                        tracing::warn!(%task, "the server says another Account started a moved Task; it stays there");
                    }
                    Err(error) => return Err(error),
                }
            }
            // Filed under the scope its events carry in their envelope.
            Thing::Project(_) | Thing::Automation(_) | Thing::Skill(_) => {
                scopes.push(thing.wire_scope(&|name| server.skill_scope(name)));
            }
        }
    }
    if scopes.is_empty() {
        return Ok(());
    }
    server.client.remove_scopes(&server.token, scopes).await
}
