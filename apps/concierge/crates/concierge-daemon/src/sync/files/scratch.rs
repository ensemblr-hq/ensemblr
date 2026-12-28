//! A Task's Scratch as the Sync server holds it (ADR 0074).
//!
//! When a turn ends, the files that are new or changed go up as blobs and
//! one `ScratchStored` event says which blob is which file. When another
//! Machine's event arrives, or before a turn starts here, the files it names
//! come down. What this Machine last agreed with the log on, per file, is
//! the store's hash cache: a file whose hash is the cached one hasn't
//! changed here, so a different version in the log is the other Machines'
//! and replaces it, while a file that is different from the cache is this
//! Machine's own change, recorded first so it is never overwritten silently.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use concierge_core::TaskId;
use concierge_event::{BlobHash, BlobRef, Event, FileContent, FilesEvent, ScratchFile};
use concierge_store::{KnownHash, ScratchEntry};

use super::blobs::{self, Outgoing, Sealed};
use super::disk::{self, Stamp};
use super::error::FilesError;
use crate::registry::Shared;
use crate::sync::ServerSession;
use crate::task::outputs::scan_for_sync;
use ensemblr_sync::files::case::Placed;
use ensemblr_sync::files::parts::Staged;

/// How many files one `ScratchStored` event lists at most.
const EVENT_FILES: usize = 500;

/// A file of the Scratch as this Machine has it.
#[derive(Debug, Clone)]
struct Local {
    /// Where it is, relative to the Scratch.
    relative: PathBuf,
    /// Where it is: absolute.
    path: PathBuf,
    /// Its length and modification time now.
    stamp: Stamp,
    /// The hash of its bytes now.
    hash: BlobHash,
    /// What this Machine read of it when it last agreed with the log.
    cached: Option<KnownHash>,
}

impl Local {
    /// Whether the file is different from what this Machine last agreed
    /// with the log on: a change made here.
    fn changed(&self) -> bool {
        self.cached.as_ref().map(|cached| cached.hash) != Some(self.hash)
    }

    /// Whether the file is as the cache says, so it wasn't read again.
    fn fresh(&self) -> bool {
        self.cached.as_ref().is_some_and(|cached| {
            cached.size == self.stamp.size && cached.mtime_nanos == self.stamp.mtime_nanos
        })
    }

    fn known(&self) -> KnownHash {
        KnownHash {
            path: self.path.clone(),
            size: self.stamp.size,
            mtime_nanos: self.stamp.mtime_nanos,
            hash: self.hash,
        }
    }
}

/// What a scan of the Scratch found, against what the cache remembers.
#[derive(Debug, Default)]
struct Scan {
    /// The Scratch that was listed.
    root: PathBuf,
    files: Vec<Local>,
    /// Files the cache remembers that are gone, relative to the Scratch.
    /// Empty when the scan didn't read every file: it can't say. A file
    /// under a directory that couldn't be listed isn't one, nor is one that
    /// is still there, however it was spelled.
    removed: Vec<PathBuf>,
    /// Files and directories that are there and couldn't be read, absolute,
    /// so nothing is known of what is in them.
    unread: Vec<PathBuf>,
}

/// Whether nothing is at `path` any more. A file that can't be looked for,
/// because a directory on the way is closed, isn't gone; and on a file
/// system that ignores case, a file the scan listed under another spelling
/// is still there.
fn gone(path: &Path) -> bool {
    matches!(
        fs::symlink_metadata(path),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
    )
}

/// Lists the Scratch at `scratch`, hashing the files whose length or
/// modification time isn't what `cache` remembers, and sweeping the
/// temporary files an earlier pass left. Blocks.
fn scan(scratch: &Path, cache: Vec<KnownHash>) -> Scan {
    let found = scan_for_sync(scratch);
    disk::sweep(&found.leftovers);
    let cache: HashMap<PathBuf, KnownHash> = cache
        .into_iter()
        .map(|known| (known.path.clone(), known))
        .collect();
    let present: HashSet<&Path> = found.files.iter().map(|file| file.path.as_path()).collect();
    let mut files = Vec::new();
    let mut unread = found.unreadable.clone();
    for file in &found.files {
        let Ok(relative) = file.path.strip_prefix(scratch) else {
            continue;
        };
        let stamp = Stamp {
            size: file.size,
            mtime_nanos: disk::nanos(file.modified),
        };
        let cached = cache.get(&file.path);
        let hash = match cached {
            Some(known) if known.size == stamp.size && known.mtime_nanos == stamp.mtime_nanos => {
                known.hash
            }
            _ => match disk::hash_below(scratch, relative) {
                Ok(hash) => hash,
                Err(error) => {
                    tracing::warn!(path = %file.path.display(), %error, "couldn't read a Scratch file to sync it");
                    unread.push(file.path.clone());
                    continue;
                }
            },
        };
        files.push(Local {
            relative: relative.to_owned(),
            path: file.path.clone(),
            stamp,
            hash,
            cached: cached.cloned(),
        });
    }
    let removed = if found.complete {
        cache
            .values()
            .filter(|known| !present.contains(known.path.as_path()))
            .filter(|known| {
                !found
                    .unreadable
                    .iter()
                    .any(|closed| known.path.starts_with(closed))
            })
            .filter(|known| gone(&known.path))
            .filter_map(|known| known.path.strip_prefix(scratch).ok())
            .map(Path::to_owned)
            .collect()
    } else {
        Vec::new()
    };
    Scan {
        root: scratch.to_owned(),
        files,
        removed,
        unread,
    }
}

/// What the log is missing of the Scratch.
#[derive(Debug, Default, PartialEq, Eq)]
struct Plan {
    /// Files changed here that the log doesn't have as they are: indexes
    /// into the scan.
    send: Vec<usize>,
    /// Files gone here that the log still has, relative to the Scratch.
    remove: Vec<PathBuf>,
    /// Files the log already has as they are, which only need remembering.
    agreed: Vec<usize>,
}

/// Compares `scan` with what the log says. A file the log names by a blob
/// in `stale`, which the server lacks, goes again, changed here or not.
fn plan(scan: &Scan, manifest: &HashMap<PathBuf, ScratchEntry>, stale: &HashSet<BlobHash>) -> Plan {
    let mut plan = Plan::default();
    for (index, local) in scan.files.iter().enumerate() {
        let logged = manifest
            .get(&local.relative)
            .and_then(|entry| match entry.content {
                FileContent::Stored(blob) => Some(blob),
                _ => None,
            });
        let lacking = logged
            .and_then(|blob| blob.seal)
            .is_some_and(|seal| stale.contains(&seal.name));
        let agrees = !lacking && logged.is_some_and(|blob| blob.hash == local.hash);
        if agrees {
            plan.agreed.push(index);
        } else if lacking || local.changed() {
            plan.send.push(index);
        }
    }
    for relative in &scan.removed {
        let held = manifest
            .get(relative)
            .is_some_and(|entry| !matches!(entry.content, FileContent::Removed));
        if held {
            plan.remove.push(relative.clone());
        }
    }
    plan
}

/// The store's hash cache under `scratch` and the log's manifest of it.
async fn read_state(
    shared: &Shared,
    task: TaskId,
    scratch: &Path,
) -> Result<(Vec<KnownHash>, HashMap<PathBuf, ScratchEntry>), FilesError> {
    let directory = scratch.to_owned();
    let (cache, entries) = shared
        .store
        .read(move |reader| {
            Ok((
                reader.known_hashes_under(&directory)?,
                reader.scratch_files(task)?,
            ))
        })
        .await?;
    let manifest = entries
        .into_iter()
        .map(|entry| (entry.path.clone(), entry))
        .collect();
    Ok((cache, manifest))
}

/// Brings `task`'s Scratch in step with the log: its own changes go up,
/// and when `apply_log` the other Machines' changes come down. Call it with
/// the Task's files locked.
///
/// # Errors
///
/// A [`FilesError`]. When `apply_log` is off, only what couldn't be sent;
/// when it is on, only what couldn't be fetched and a store that fails, since
/// what couldn't be sent is left where it is. A removal the store didn't take
/// stops the pass, or the file would be fetched back.
pub(super) async fn sync(
    shared: &Shared,
    server: &ServerSession,
    task: TaskId,
    apply_log: bool,
) -> Result<(), FilesError> {
    sync_counting(shared, server, task, apply_log, &HashSet::new())
        .await
        .map(drop)
}

/// [`sync`], answering how many files another try may still get past. With
/// `apply_log`, the log's files that didn't come down for a failure of this
/// computer ([`FilesError::is_local`]): a move that removes the server's copy
/// next waits for them. Without, this Machine's files the server didn't take
/// for now ([`Sealed::Left`]), the Account being full or locked: a move from
/// This Machine only waits for them. A file the log names by a blob in `stale` goes again: a
/// move's, which the Account it came back to never held.
pub(super) async fn sync_counting(
    shared: &Shared,
    server: &ServerSession,
    task: TaskId,
    apply_log: bool,
    stale: &HashSet<BlobHash>,
) -> Result<usize, FilesError> {
    let scratch = shared.layout.scratch(task);
    let (cache, manifest) = read_state(shared, task, &scratch).await?;
    let found = {
        let scratch = scratch.clone();
        tokio::task::spawn_blocking(move || scan(&scratch, cache))
            .await
            .map_err(|_| FilesError::Stopped)?
    };
    let plan = plan(&found, &manifest, stale);
    let sent = match send_changes(shared, server, task, &found, &plan).await {
        Ok(sent) => sent,
        Err(error) if apply_log && !matches!(error, FilesError::Store(_)) => {
            tracing::warn!(%task, %error, "couldn't send a Scratch's changes before taking the others'");
            HashSet::new()
        }
        Err(error) => return Err(error),
    };
    remember(shared, &found, &plan, &sent).await?;
    if apply_log {
        return bring_down(shared, server, task, &scratch, &found, &sent).await;
    }
    Ok(plan.send.len().saturating_sub(sent.len()))
}

/// Sends the blobs of `plan` and records what they and the removals say, in
/// one event for every `EVENT_FILES` files. The removals are recorded even
/// when the upload fails: a removal the log didn't hear of would be fetched
/// back.
///
/// `shared` and `server` are the daemon and the session, `task` owns the
/// Scratch that `found` scanned. Returns the indexes of the files that are
/// in the log now.
///
/// # Errors
///
/// A [`FilesError`] when the upload or the store fails.
async fn send_changes(
    shared: &Shared,
    server: &ServerSession,
    task: TaskId,
    found: &Scan,
    plan: &Plan,
) -> Result<HashSet<usize>, FilesError> {
    let sending: Vec<(usize, &Local)> = plan
        .send
        .iter()
        .filter_map(|&index| found.files.get(index).map(|local| (index, local)))
        .collect();
    let outgoing: Vec<Outgoing> = sending
        .iter()
        .map(|(_, local)| Outgoing {
            hash: local.hash,
            size: local.stamp.size,
            root: found.root.clone(),
            relative: local.relative.clone(),
        })
        .collect();
    let sent = if outgoing.is_empty() {
        Ok(Vec::new())
    } else {
        let limit = shared.files.file_limit(server).await;
        blobs::send_sealed(server, limit, shared.layout.data(), &outgoing).await
    };
    let mut files = Vec::new();
    let mut recorded = HashSet::new();
    for ((index, local), result) in sending.iter().zip(sent.as_deref().unwrap_or_default()) {
        let content = match result {
            Sealed::Stored(seal) => FileContent::Stored(BlobRef {
                hash: local.hash,
                size: local.stamp.size,
                seal: Some(*seal),
            }),
            Sealed::TooLarge => FileContent::TooLarge {
                size: local.stamp.size,
            },
            Sealed::Left => continue,
        };
        recorded.insert(*index);
        files.push(ScratchFile {
            path: local.relative.clone(),
            content,
        });
    }
    files.extend(plan.remove.iter().map(|relative| ScratchFile {
        path: relative.clone(),
        content: FileContent::Removed,
    }));
    for chunk in files.chunks(EVENT_FILES) {
        shared
            .store
            .append(vec![Event::Files(FilesEvent::ScratchStored {
                task,
                files: chunk.to_vec(),
            })])
            .await?;
    }
    sent.map(|_| recorded)
}

/// Remembers the files of `found` this Machine and the log now agree on, or
/// that were only touched, so they aren't read again.
async fn remember(
    shared: &Shared,
    found: &Scan,
    plan: &Plan,
    recorded: &HashSet<usize>,
) -> Result<(), FilesError> {
    let agreed: HashSet<usize> = plan.agreed.iter().copied().collect();
    let hashes: Vec<KnownHash> = found
        .files
        .iter()
        .enumerate()
        .filter(|(index, local)| {
            let settled = agreed.contains(index) || recorded.contains(index) || !local.changed();
            settled && (local.changed() || !local.fresh())
        })
        .map(|(_, local)| local.known())
        .collect();
    shared.store.remember_hashes(hashes).await?;
    Ok(())
}

/// What [`bring`] did about a file of the log.
enum Brought {
    /// It is here already.
    Held,
    /// Something else is there, which the scan didn't read; it stays.
    Unread,
    /// Its bytes were written, and read back.
    Fetched(KnownHash),
}

/// Fetches `blob` from `server` into `task`'s `scratch` at `relative`. A file
/// the scan didn't `list` is never written over.
///
/// # Errors
///
/// A [`FilesError`] when what is there can't be checked, or the fetch fails.
async fn bring(
    server: &ServerSession,
    data: &Path,
    task: TaskId,
    scratch: &Path,
    relative: &Path,
    blob: &BlobRef,
    listed: bool,
) -> Result<Brought, FilesError> {
    if !listed && let Some(holds) = held(scratch.to_owned(), relative.to_owned(), blob.hash).await?
    {
        return Ok(if holds {
            Brought::Held
        } else {
            Brought::Unread
        });
    }
    fetch_file(server, data, task, scratch, relative, blob)
        .await
        .map(Brought::Fetched)
}

/// The names the scan `found` under `scratch`, the unread ones included.
fn listed(scratch: &Path, found: &Scan) -> Placed {
    let unread = found
        .unread
        .iter()
        .filter_map(|path| path.strip_prefix(scratch).ok());
    let mut placed = Placed::default();
    for relative in found
        .files
        .iter()
        .map(|local| local.relative.as_path())
        .chain(unread)
    {
        placed.add(relative);
    }
    placed
}

/// Writes the files the log has that this Machine's don't match, and
/// removes the ones it says were removed, in the order the log says them. A
/// file changed here that isn't in the log yet stays as it is. A file that
/// can't be put here, such as one whose path climbs out of the Scratch or
/// lands on a link, is left out and the rest come down; only a server or
/// store that fails stops the pass. A file the scan didn't list is never
/// written over: the scan may have had no way to read it, or stopped at its
/// caps. Answers how many were left out for a failure of this computer, those
/// unlisted files among them unless they hold the log's bytes already.
///
/// The names on this computer are kept, to tell a file the file system would
/// take for another of a different case (ADR 0074). `found` is the scan and
/// `recorded` the files that are in the log now.
///
/// # Errors
///
/// A [`FilesError`] when the server or the store fails.
async fn bring_down(
    shared: &Shared,
    server: &ServerSession,
    task: TaskId,
    scratch: &Path,
    found: &Scan,
    recorded: &HashSet<usize>,
) -> Result<usize, FilesError> {
    let (_, manifest) = read_state(shared, task, scratch).await?;
    let local: HashMap<&Path, (usize, &Local)> = found
        .files
        .iter()
        .enumerate()
        .map(|(index, local)| (local.relative.as_path(), (index, local)))
        .collect();
    let mut entries: Vec<&ScratchEntry> = manifest.values().collect();
    entries.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.path.cmp(&b.path)));
    let mut placed = listed(scratch, found);
    let mut fetched: Vec<KnownHash> = Vec::new();
    let mut outcome = Ok(());
    let mut left = 0;
    for entry in entries {
        let here = local.get(entry.path.as_path());
        if let Some((index, local)) = here
            && local.changed()
            && !recorded.contains(index)
        {
            tracing::warn!(path = %entry.path.display(), "kept a Scratch file changed here that the log doesn't have yet");
            continue;
        }
        match entry.content {
            FileContent::Stored(blob) => {
                if here.is_some_and(|(_, local)| local.hash == blob.hash) {
                    continue;
                }
                if placed.shadowed(scratch, &entry.path) {
                    tracing::info!(path = %entry.path.display(), "left a Scratch file out: another file here has the same name in other letters");
                    continue;
                }
                let brought = bring(
                    server,
                    shared.layout.data(),
                    task,
                    scratch,
                    &entry.path,
                    &blob,
                    here.is_some(),
                )
                .await;
                match brought {
                    Ok(Brought::Held) => {}
                    Ok(Brought::Unread) => {
                        tracing::warn!(path = %entry.path.display(), "kept a Scratch file the scan didn't read");
                        left += 1;
                    }
                    Ok(Brought::Fetched(known)) => {
                        placed.add(&entry.path);
                        fetched.push(known);
                    }
                    Err(error) if error.is_about_one_file() => {
                        tracing::warn!(path = %entry.path.display(), %error, "couldn't bring a Scratch file down");
                        left += usize::from(error.is_local());
                    }
                    Err(error) => {
                        outcome = Err(error);
                        break;
                    }
                }
            }
            FileContent::Removed => {
                if let Some((_, local)) = here {
                    remove_file(scratch.to_owned(), local.relative.clone()).await?;
                }
            }
            FileContent::TooLarge { .. } => {}
        }
    }
    shared.store.remember_hashes(fetched).await?;
    outcome.map(|()| left)
}

/// Whether what is already at `relative` under `scratch` is a regular file
/// holding the bytes `hash` names; `None` when nothing is there. A directory
/// and a file that can't be read don't hold them. The path is checked first,
/// so nothing is read through a link or outside the Scratch.
///
/// # Errors
///
/// A [`FilesError`] when no file may be put at that path, or the daemon is
/// stopping.
async fn held(
    scratch: PathBuf,
    relative: PathBuf,
    hash: BlobHash,
) -> Result<Option<bool>, FilesError> {
    disk::blocking(move || {
        let path = disk::place_inside(&scratch, &relative)?;
        Ok((!gone(&path)).then(|| {
            fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_file())
                && disk::hash_below(&scratch, &relative).is_ok_and(|held| held == hash)
        }))
    })
    .await?
}

/// Fetches `blob` into the Scratch at `relative`, and reads what it made.
/// The download waits in the staging directory under `data`, so nothing is
/// written in the Scratch, which the Task writes in too, until the file is
/// whole; then it is put there without following a link.
///
/// # Errors
///
/// A [`FilesError`] when the file may not be put there, or can't be fetched
/// or written.
pub(super) async fn fetch_file(
    server: &ServerSession,
    data: &Path,
    task: TaskId,
    scratch: &Path,
    relative: &Path,
    blob: &BlobRef,
) -> Result<KnownHash, FilesError> {
    let (destination, staging) = {
        let (scratch, relative, data) = (scratch.to_owned(), relative.to_owned(), data.to_owned());
        disk::blocking(move || {
            let destination = disk::place_inside(&scratch, &relative)?;
            Ok::<_, FilesError>((destination, disk::staging(&data)?))
        })
        .await??
    };
    let mut staged = Staged::default();
    let fetched = staged.add(disk::temporary_in(&staging));
    blobs::fetch_sealed(server, blob, Some(task), &fetched).await?;
    let stamp = {
        let (scratch, relative) = (scratch.to_owned(), relative.to_owned());
        disk::blocking(move || disk::install_staged(&fetched, &scratch, &relative)).await??
    };
    Ok(KnownHash {
        path: destination,
        size: stamp.size,
        mtime_nanos: stamp.mtime_nanos,
        hash: blob.hash,
    })
}

/// Removes the file at `relative` in the Scratch at `scratch`, which the log
/// says was removed. One that is gone already is what was wanted, and one
/// that can't be removed, such as one a link now leads to, is left.
///
/// # Errors
///
/// A [`FilesError`] when the daemon is stopping.
async fn remove_file(scratch: PathBuf, relative: PathBuf) -> Result<(), FilesError> {
    disk::blocking(move || match disk::remove_below(&scratch, &relative) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => {
            let path = scratch.join(relative);
            tracing::warn!(path = %path.display(), %error, "couldn't remove a Scratch file the log says was removed");
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, SystemTime};

    use concierge_core::MachineId;
    use concierge_event::{BlobHash, BlobRef, BlobSeal, FileContent, Hlc};
    use concierge_store::{KnownHash, ScratchEntry};
    use uuid::Uuid;

    use super::{Local, Plan, Scan, plan, remove_file, scan};
    use crate::sync::files::disk::{Stamp, nanos};

    fn entry(path: &str, content: FileContent) -> (PathBuf, ScratchEntry) {
        (
            PathBuf::from(path),
            ScratchEntry {
                path: PathBuf::from(path),
                content,
                machine: MachineId::from_uuid(Uuid::from_u128(9)),
                at: Hlc::new(1, 0),
            },
        )
    }

    fn stored(text: &str) -> FileContent {
        FileContent::Stored(BlobRef {
            hash: BlobHash::of(text.as_bytes()),
            size: text.len() as u64,
            seal: None,
        })
    }

    fn local(path: &str, text: &str, known: Option<&str>) -> Local {
        let stamp = Stamp {
            size: text.len() as u64,
            mtime_nanos: 10,
        };
        Local {
            relative: PathBuf::from(path),
            path: PathBuf::from("/scratch").join(path),
            stamp,
            hash: BlobHash::of(text.as_bytes()),
            cached: known.map(|known| KnownHash {
                path: PathBuf::from("/scratch").join(path),
                size: known.len() as u64,
                mtime_nanos: 10,
                hash: BlobHash::of(known.as_bytes()),
            }),
        }
    }

    /// A scan that read every file, holding `files` and saying `removed` are
    /// gone. Returns it.
    fn scan_of(files: Vec<Local>, removed: &[&str]) -> Scan {
        Scan {
            root: PathBuf::from("/scratch"),
            files,
            removed: removed.iter().map(PathBuf::from).collect(),
            unread: Vec::new(),
        }
    }

    #[test]
    fn a_new_file_goes_up() {
        let found = scan_of(vec![local("a.md", "hello", None)], &[]);

        assert_eq!(
            plan(&found, &HashMap::new(), &HashSet::new()),
            Plan {
                send: vec![0],
                ..Plan::default()
            }
        );
    }

    #[test]
    fn a_file_changed_here_since_the_last_agreement_goes_up() {
        let found = scan_of(vec![local("a.md", "new", Some("old"))], &[]);
        let manifest = HashMap::from([entry("a.md", stored("old"))]);

        assert_eq!(plan(&found, &manifest, &HashSet::new()).send, vec![0]);
    }

    #[test]
    fn a_file_the_log_already_has_as_it_is_only_needs_remembering() {
        let found = scan_of(vec![local("a.md", "same", None)], &[]);
        let manifest = HashMap::from([entry("a.md", stored("same"))]);

        assert_eq!(
            plan(&found, &manifest, &HashSet::new()),
            Plan {
                agreed: vec![0],
                ..Plan::default()
            }
        );
    }

    #[test]
    fn a_file_the_log_has_by_a_blob_the_server_lacks_goes_up_again() {
        let name = BlobHash::of(b"sealed for the first Account");
        let sealed = FileContent::Stored(BlobRef {
            hash: BlobHash::of(b"same"),
            size: 4,
            seal: Some(BlobSeal { name, key: [1; 32] }),
        });
        let found = scan_of(vec![local("a.md", "same", Some("same"))], &[]);
        let manifest = HashMap::from([entry("a.md", sealed)]);

        assert_eq!(
            plan(&found, &manifest, &HashSet::from([name])).send,
            vec![0]
        );
        assert_eq!(
            plan(&found, &manifest, &HashSet::new()).agreed,
            vec![0],
            "a blob the server holds is only remembered"
        );
    }

    #[test]
    fn a_file_unchanged_here_that_the_log_changed_is_left_for_the_log_to_replace() {
        let found = scan_of(vec![local("a.md", "old", Some("old"))], &[]);
        let manifest = HashMap::from([entry("a.md", stored("newer"))]);

        assert_eq!(plan(&found, &manifest, &HashSet::new()), Plan::default());
    }

    #[test]
    fn a_file_removed_here_is_removed_in_the_log_once() {
        let found = scan_of(vec![], &["gone.md", "never-sent.md", "already.md"]);
        let manifest = HashMap::from([
            entry("gone.md", stored("x")),
            entry("already.md", FileContent::Removed),
        ]);

        assert_eq!(
            plan(&found, &manifest, &HashSet::new()).remove,
            vec![PathBuf::from("gone.md")]
        );
    }

    #[test]
    fn a_file_too_large_stays_on_the_machine_that_has_it_and_isnt_asked_for_again() {
        let found = scan_of(vec![local("big.bin", "xxxx", Some("xxxx"))], &[]);
        let manifest = HashMap::from([entry("big.bin", FileContent::TooLarge { size: 4 })]);

        assert_eq!(plan(&found, &manifest, &HashSet::new()), Plan::default());
    }

    #[test]
    fn a_scan_hashes_only_the_files_whose_stamp_changed() {
        let directory = tempfile::tempdir().unwrap();
        let scratch = directory.path();
        fs::write(scratch.join("same.md"), "kept").unwrap();
        fs::write(scratch.join("edited.md"), "after").unwrap();
        fs::create_dir(scratch.join(".claude")).unwrap();
        fs::write(scratch.join(".claude/settings.json"), "{}").unwrap();
        fs::create_dir(scratch.join("attachments")).unwrap();
        let stamp = |name: &str| {
            let metadata = fs::metadata(scratch.join(name)).unwrap();
            (metadata.len(), nanos(metadata.modified().ok()))
        };
        let (size, mtime_nanos) = stamp("same.md");
        // The cache says `same.md` holds other bytes than it does: a scan
        // that trusts the stamp doesn't read it, so it reports the cached
        // hash.
        let cache = vec![KnownHash {
            path: scratch.join("same.md"),
            size,
            mtime_nanos,
            hash: BlobHash::of(b"what the cache remembers"),
        }];

        let found = scan(scratch, cache);

        let by_name: HashMap<_, _> = found
            .files
            .iter()
            .map(|local| (local.relative.clone(), local))
            .collect();
        assert_eq!(
            by_name[Path::new("same.md")].hash,
            BlobHash::of(b"what the cache remembers")
        );
        assert!(by_name[Path::new("same.md")].fresh());
        assert_eq!(by_name[Path::new("edited.md")].hash, BlobHash::of(b"after"));
        assert!(!by_name[Path::new("edited.md")].fresh());
        assert!(
            !by_name.contains_key(Path::new(".claude/settings.json")),
            "Claude Code's own configuration isn't synced"
        );
    }

    #[test]
    fn a_scan_includes_the_attachments_and_the_work_folder_and_reports_what_went_away() {
        let directory = tempfile::tempdir().unwrap();
        let scratch = directory.path();
        fs::create_dir_all(scratch.join("attachments")).unwrap();
        fs::write(scratch.join("attachments/a.pdf"), "pdf").unwrap();
        fs::create_dir_all(scratch.join(".work/shots")).unwrap();
        fs::write(scratch.join(".work/shots/1.png"), "png").unwrap();
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(5);
        let cache = vec![KnownHash {
            path: scratch.join("deleted.md"),
            size: 1,
            mtime_nanos: nanos(Some(old)),
            hash: BlobHash::of(b"x"),
        }];

        let found = scan(scratch, cache);

        let names: Vec<_> = found
            .files
            .iter()
            .map(|local| local.relative.clone())
            .collect();
        assert!(
            names.contains(&PathBuf::from("attachments/a.pdf")),
            "{names:?}"
        );
        assert!(
            names.contains(&PathBuf::from(".work/shots/1.png")),
            "{names:?}"
        );
        assert_eq!(found.removed, vec![PathBuf::from("deleted.md")]);
    }

    #[test]
    fn a_cached_file_under_a_directory_that_cant_be_listed_isnt_gone() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let scratch = directory.path();
        fs::create_dir(scratch.join("closed")).unwrap();
        fs::write(scratch.join("closed/a.md"), "a").unwrap();
        fs::write(scratch.join("open.md"), "o").unwrap();
        let cache = vec![
            KnownHash {
                path: scratch.join("closed/a.md"),
                size: 1,
                mtime_nanos: 1,
                hash: BlobHash::of(b"a"),
            },
            KnownHash {
                path: scratch.join("really-gone.md"),
                size: 1,
                mtime_nanos: 1,
                hash: BlobHash::of(b"x"),
            },
        ];
        fs::set_permissions(scratch.join("closed"), fs::Permissions::from_mode(0o000)).unwrap();
        let can_list = fs::read_dir(scratch.join("closed")).is_ok();

        let found = scan(scratch, cache);

        // Let the temporary directory be removed.
        fs::set_permissions(scratch.join("closed"), fs::Permissions::from_mode(0o755)).unwrap();
        if can_list {
            // Running as a user that nothing is closed to.
            return;
        }
        assert_eq!(found.removed, vec![PathBuf::from("really-gone.md")]);
    }

    #[test]
    fn a_cached_name_the_file_system_still_finds_under_another_spelling_isnt_gone() {
        let directory = tempfile::tempdir().unwrap();
        let scratch = directory.path();
        fs::write(scratch.join("report.md"), "x").unwrap();
        let cache = vec![KnownHash {
            path: scratch.join("Report.md"),
            size: 1,
            mtime_nanos: 1,
            hash: BlobHash::of(b"x"),
        }];

        let found = scan(scratch, cache);

        // Where case doesn't matter, `Report.md` is the file that is there.
        let ignores_case = scratch.join("Report.md").exists();
        assert_eq!(found.removed.is_empty(), ignores_case);
    }

    #[tokio::test]
    async fn a_removal_the_log_names_doesnt_go_through_a_swapped_directory() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret"), "mine").unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("sub")).unwrap();

        remove_file(root.path().to_owned(), PathBuf::from("sub/secret"))
            .await
            .unwrap();

        assert!(outside.path().join("secret").exists());
    }
}
