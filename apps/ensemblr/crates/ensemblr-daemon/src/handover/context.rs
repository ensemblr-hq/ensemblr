//! A Workspace's `.context/` as files and events (plan §2.5.6; Concierge
//! ADR 0074): git never sees it (its `.gitignore` ignores everything), so
//! the files that changed go up as blobs and one `ContextStored` says
//! which is which, and come down on the Machine that takes the Workspace.
//!
//! What this Machine last sent or brought down of each file is in
//! `context_hashes`, by size and modification time, so an unchanged file
//! isn't hashed again. A path from the log is a `RepoPath`, so it can't
//! climb out; each file is put through `place_inside`, which refuses a
//! link on the way or in its place, and a file that can't be put is left
//! while the rest still lands. Of two names that differ only by case on a
//! volume that ignores case, the first in path order wins.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ensemblr_core::RepoPath;
use ensemblr_core::WorkspaceId;
use ensemblr_core::sync::{ContextContent, ContextFile, SyncEvent};
use ensemblr_event::BlobHash;
use ensemblr_sync::files::case::Placed;
use ensemblr_sync::files::disk::{self, Stamp};
use ensemblr_sync::files::parts::refuse_links;
use rusqlite::{Transaction, params};

use super::{HandoverError, PREFIX, blocking, rows};
use crate::shared::Shared;
use crate::store::StoreError;
use crate::sync::port::SyncPort;

/// The folder, in a worktree.
const FOLDER: &str = ".context";

/// What keeps the folder out of git, which every Machine writes itself.
const IGNORE: &str = ".gitignore";

/// How many files one `ContextStored` lists at most.
const EVENT_FILES: usize = 500;

/// A file of the folder as this Machine has it.
#[derive(Debug, Clone)]
struct Local {
    path: RepoPath,
    stamp: Stamp,
    hash: BlobHash,
}

/// Keeps `.context/` out of git in `worktree`: a `.gitignore` inside it
/// that ignores everything, as a new Workspace has.
pub(super) fn ignore(worktree: &Path) -> io::Result<()> {
    let folder = worktree.join(FOLDER);
    disk::private_directory(&folder)?;
    let ignore = folder.join(IGNORE);
    if fs::symlink_metadata(&ignore).is_err() {
        disk::write_whole(&ignore, b"*\n", PREFIX)?;
    }
    Ok(())
}

/// The cached hashes of `workspace`'s files, by path.
fn cached(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<HashMap<String, (Stamp, BlobHash)>, HandoverError> {
    shared
        .state
        .store()
        .read(|sql| {
            let mut statement = sql.prepare_cached(
                "SELECT path, size, mtime_ns, hash FROM context_hashes WHERE workspace = ?1",
            )?;
            let rows = statement.query_map([workspace.to_string()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?;
            let mut cached = HashMap::new();
            for row in rows {
                let (path, size, mtime_nanos, hash) = row?;
                if let (Ok(size), Ok(hash)) = (u64::try_from(size), hash.parse()) {
                    cached.insert(path, (Stamp { size, mtime_nanos }, hash));
                }
            }
            Ok(cached)
        })
        .map_err(|error| rows::store_failed(&error))
}

/// Remembers `files` as this Machine has them now.
fn put_cached(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    files: &[(RepoPath, Option<(Stamp, BlobHash)>)],
) -> Result<(), StoreError> {
    for (path, known) in files {
        match known {
            Some((stamp, hash)) => sql.execute(
                "INSERT OR REPLACE INTO context_hashes (workspace, path, size, mtime_ns, hash) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    workspace.to_string(),
                    path.as_str(),
                    i64::try_from(stamp.size).unwrap_or(i64::MAX),
                    stamp.mtime_nanos,
                    hash.to_string()
                ],
            )?,
            None => sql.execute(
                "DELETE FROM context_hashes WHERE workspace = ?1 AND path = ?2",
                params![workspace.to_string(), path.as_str()],
            )?,
        };
    }
    Ok(())
}

/// Every file under `folder`, hashed unless `cached` has it at the same
/// stamp. Links and leftovers aren't files of the folder; one that can't
/// be read is left out, so the scan isn't whole and nothing is removed.
fn scan(folder: &Path, cached: &HashMap<String, (Stamp, BlobHash)>) -> (Vec<Local>, bool) {
    let mut found = Vec::new();
    let mut whole = true;
    let mut pending = vec![(folder.to_owned(), None::<RepoPath>)];
    while let Some((directory, relative)) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            whole = false;
            continue;
        };
        for entry in entries.flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                whole = false;
                continue;
            };
            if disk::is_leftover(&name, PREFIX) || (relative.is_none() && name == IGNORE) {
                continue;
            }
            let path = match &relative {
                Some(parent) => parent.join(&name),
                None => RepoPath::parse(&name),
            };
            let (Ok(path), Ok(kind)) = (path, entry.file_type()) else {
                whole = false;
                continue;
            };
            if kind.is_dir() {
                pending.push((entry.path(), Some(path)));
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                whole = false;
                continue;
            };
            let stamp = Stamp::of(&metadata);
            let hash = match cached.get(path.as_str()) {
                Some((known, hash)) if *known == stamp => *hash,
                _ => {
                    let Ok(hash) = disk::hash_file(&entry.path()) else {
                        whole = false;
                        continue;
                    };
                    hash
                }
            };
            found.push(Local { path, stamp, hash });
        }
    }
    (found, whole)
}

/// Sends the files of `worktree`'s `.context/` that differ from what
/// `logged` (the log's newest of each) says, and marks the ones gone,
/// in `ContextStored` events. A file over the server's limit goes as its
/// size.
pub(super) async fn send(
    shared: &Shared,
    port: &impl SyncPort,
    (workspace, worktree): (WorkspaceId, &Path),
    logged: &BTreeMap<RepoPath, ContextContent>,
) -> Result<(), HandoverError> {
    let folder = worktree.join(FOLDER);
    let cached = cached(shared, workspace)?;
    let (found, whole) = blocking(move || scan(&folder, &cached)).await?;
    let most = port.max_file();
    let changed: Vec<&Local> = found
        .iter()
        .filter(|file| match logged.get(&file.path) {
            Some(ContextContent::Stored { blob }) => blob.hash != file.hash,
            Some(ContextContent::TooLarge { size }) => *size != file.stamp.size,
            Some(ContextContent::Removed) | None => true,
        })
        .collect();
    let (large, small): (Vec<&Local>, Vec<&Local>) = changed
        .into_iter()
        .partition(|file| most > 0 && file.stamp.size > most);
    let paths: Vec<PathBuf> = small
        .iter()
        .map(|file| worktree.join(FOLDER).join(file.path.as_str()))
        .collect();
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let blobs = if refs.is_empty() {
        Vec::new()
    } else {
        port.upload(&refs).await?
    };
    let mut files: Vec<ContextFile> = small
        .iter()
        .zip(blobs)
        .map(|(file, blob)| ContextFile {
            path: file.path.clone(),
            content: ContextContent::Stored { blob },
        })
        .collect();
    files.extend(large.iter().map(|file| ContextFile {
        path: file.path.clone(),
        content: ContextContent::TooLarge {
            size: file.stamp.size,
        },
    }));
    let mut known: Vec<(RepoPath, Option<(Stamp, BlobHash)>)> = found
        .iter()
        .map(|file| (file.path.clone(), Some((file.stamp, file.hash))))
        .collect();
    if whole {
        let present: Vec<&RepoPath> = found.iter().map(|file| &file.path).collect();
        for (path, content) in logged {
            if !matches!(content, ContextContent::Removed) && !present.contains(&path) {
                files.push(ContextFile {
                    path: path.clone(),
                    content: ContextContent::Removed,
                });
                known.push((path.clone(), None));
            }
        }
    }
    if files.is_empty() {
        return Ok(());
    }
    let mut events = files.chunks(EVENT_FILES).peekable();
    while let Some(batch) = events.next() {
        let event = SyncEvent::ContextStored {
            files: batch.to_vec(),
        };
        let last = events.peek().is_none();
        rows::record(shared, workspace, event, |sql| {
            if last {
                put_cached(sql, workspace, &known)
            } else {
                Ok(())
            }
        })?;
    }
    Ok(())
}

/// Brings `logged` down into `worktree`'s `.context/`: each stored file
/// that differs from this Machine's, and each removal. A file that can't
/// be put safely is logged and left; the others still land.
pub(super) async fn bring_down(
    shared: &Shared,
    port: &impl SyncPort,
    (workspace, worktree): (WorkspaceId, &Path),
    logged: &BTreeMap<RepoPath, ContextContent>,
) -> Result<(), HandoverError> {
    let folder = worktree.join(FOLDER);
    let mut placed = Placed::default();
    let mut known = Vec::new();
    for (path, content) in logged {
        let relative = Path::new(path.as_str());
        let target = folder.join(relative);
        match content {
            ContextContent::Stored { blob } => {
                if placed.shadowed(&folder, relative) {
                    tracing::warn!(path = %path, "a .context/ file differs only by case from another; the first stays");
                    continue;
                }
                placed.add(relative);
                let (current, root) = (target.clone(), folder.clone());
                let same = blocking(move || {
                    let parent = current.parent().unwrap_or(&root);
                    refuse_links(&root, parent).ok()?;
                    disk::hash_file(&current).ok()
                })
                .await?
                .is_some_and(|hash| hash == blob.hash);
                if !same {
                    let at = match disk::place_inside(&folder, relative) {
                        Ok(at) => at,
                        Err(unplaceable) => {
                            tracing::warn!(
                                ?unplaceable,
                                "a .context/ file can't be put safely; leaving it"
                            );
                            continue;
                        }
                    };
                    if let Err(problem) = port.download(blob, &at).await {
                        tracing::warn!(%problem, path = %path, "couldn't bring a .context/ file down");
                        continue;
                    }
                }
                let stamp = fs::symlink_metadata(&target).map(|metadata| Stamp::of(&metadata));
                known.push((path.clone(), stamp.ok().map(|stamp| (stamp, blob.hash))));
            }
            ContextContent::Removed => {
                let on_the_way = target
                    .parent()
                    .map_or(Ok(()), |parent| refuse_links(&folder, parent));
                if on_the_way.is_ok()
                    && fs::symlink_metadata(&target).is_ok_and(|metadata| !metadata.is_dir())
                    && let Err(error) = fs::remove_file(&target)
                {
                    tracing::warn!(%error, path = %path, "couldn't remove a .context/ file");
                }
                known.push((path.clone(), None));
            }
            ContextContent::TooLarge { .. } => {}
        }
    }
    shared
        .state
        .store()
        .local(|sql| put_cached(sql, workspace, &known))
        .map_err(|error| rows::store_failed(&error))
}
