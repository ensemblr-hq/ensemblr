//! Sync of a Muse Code session, which is several files: the session's own and
//! one for each Subagent, each at a path below Muse's `sessions/` that names
//! no other Machine's folders.
//!
//! Every part the log records holds one file's appended bytes behind a header
//! line naming that path and where the bytes start, so the parts replay in
//! order into the same files anywhere.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::{self, Read as _, Seek as _, Write as _};
use std::path::{Path, PathBuf};

use concierge_core::{Task, TaskId};
use concierge_event::{BlobHash, BlobRef, Event, FilesEvent};
use concierge_store::SessionParts;
use ensemblr_muse::{restored_file, session_files};
use ensemblr_sync::files::parts::{Inspected, Staged, inspect, pieces};
use serde::{Deserialize, Serialize};

use super::{Parts, hashes_of, meta_key};
use crate::registry::Shared;
use crate::sync::ServerSession;
use crate::sync::files::blobs::{self, Outgoing, Sealed};
use crate::sync::files::disk;
use crate::sync::files::error::FilesError;

/// Room a part's header takes out of the server's file limit.
const HEADER_ROOM: u64 = 512;

/// What this Machine says it has sent or put back of a Muse session.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Held {
    session: String,
    parts: Vec<String>,
    files: BTreeMap<String, HeldFile>,
}

/// How much of one file the parts hold, and the hash of those bytes.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct HeldFile {
    bytes: u64,
    hash: String,
}

/// The line that starts every part.
#[derive(Debug, Serialize, Deserialize)]
struct Header {
    /// The file's path below Muse's `sessions/`.
    file: String,
    /// Where in the file the part's bytes start.
    at: u64,
}

/// What this Machine holds of `task`'s session, if it says.
async fn read_held(shared: &Shared, task: TaskId) -> Result<Option<Held>, FilesError> {
    let saved = shared.store.meta(&meta_key(task)).await?;
    Ok(saved.and_then(|saved| serde_json::from_str(&saved).ok()))
}

/// Returns `task`'s files below `data`, each inspected against `held`.
/// Propagates discovery and read errors.
fn inspect_all(
    data: &Path,
    task: &Task,
    held: Option<&Held>,
) -> io::Result<Vec<(String, PathBuf, Inspected)>> {
    let mut found = Vec::new();
    for (relative, path) in session_files(data, task.session())? {
        let Some(name) = relative.to_str().map(ToOwned::to_owned) else {
            continue;
        };
        let asked = held
            .and_then(|held| held.files.get(&name))
            .map(|file| (file.bytes, file.hash.as_str()));
        if let Some(inspected) = inspect(&path, asked)? {
            let inspected = Inspected {
                prefix_matches: inspected.prefix_matches
                    || asked.is_some_and(|(bytes, hash)| {
                        bytes == 0 && hash == BlobHash::of(b"").to_string()
                    }),
                ..inspected
            };
            found.push((name, path, inspected));
        }
    }
    Ok(found)
}

/// Returns [`inspect_all`]'s answer for `task`'s files below `data` and what is
/// `held` of them, read off the async runtime.
async fn inspected(
    data: &Path,
    task: &Task,
    held: Option<&Held>,
) -> Result<Vec<(String, PathBuf, Inspected)>, FilesError> {
    let (from, task, held) = (data.to_owned(), task.clone(), held.cloned());
    disk::blocking(move || inspect_all(&from, &task, held.as_ref()))
        .await?
        .map_err(|error| FilesError::disk("read", data, error))
}

/// Whether `log` names a part that is `stale`: the server lacks it.
fn lacks_any(log: &SessionParts, stale: &HashSet<BlobHash>) -> bool {
    log.parts
        .iter()
        .any(|part| part.seal.is_some_and(|seal| stale.contains(&seal.name)))
}

/// The bytes to send of a file `inspected` now, of which the server `had` so
/// many: from its start when they no longer match, or `None` when it has them
/// all or no line is complete.
fn unsent(had: Option<u64>, inspected: &Inspected) -> Option<(u64, u64)> {
    let from = had.filter(|_| inspected.prefix_matches);
    let empty =
        inspected.complete == 0 && (inspected.length > 0 || had.is_none_or(|bytes| bytes == 0));
    (from != Some(inspected.complete) && !empty).then_some((from.unwrap_or(0), inspected.complete))
}

/// Sends `task`'s new session bytes from `shared` to `server`, resending
/// files whose parts are named in `stale`. Returns true when uploads finish
/// or oversized lines stay local, and false when a required upload must wait.
///
/// # Errors
///
/// A [`FilesError`].
pub(super) async fn upload(
    shared: &Shared,
    server: &ServerSession,
    task: &Task,
    stale: &HashSet<BlobHash>,
) -> Result<bool, FilesError> {
    let id = task.id();
    let session = task.session().to_string();
    let data = shared.layout.muse_state(id);
    let log: Option<SessionParts> = shared
        .store
        .read(move |reader| reader.session_parts(id))
        .await?;
    let lacking = log.as_ref().is_some_and(|log| lacks_any(log, stale));
    let log_hashes = log.map(|log| hashes_of(&log.parts)).unwrap_or_default();
    let held = read_held(shared, id)
        .await?
        .filter(|held| !lacking && held.session == session && held.parts == log_hashes);
    let found = inspected(&data, task, held.as_ref()).await?;
    let first = held.as_ref().map_or(0, |held| held.parts.len());
    let mut now = Held {
        session,
        ..held.clone().unwrap_or_default()
    };
    let mut sent: Vec<BlobRef> = Vec::new();
    for (name, path, inspected) in found {
        let had = now.files.get(&name).map(|file| file.bytes);
        let Some(range) = unsent(had, &inspected) else {
            continue;
        };
        match send_file(shared, server, (&name, &path), range).await? {
            Parts::Done(parts) => sent.extend(parts),
            Parts::TooLarge => {
                tracing::warn!(task = %id, "a line of the transcript is too large for the Sync server, so it stays here");
                if !name.contains("/subagent/") {
                    return Ok(true);
                }
                continue;
            }
            Parts::Left => return Ok(false),
        }
        now.files.insert(
            name,
            HeldFile {
                bytes: inspected.complete,
                hash: inspected.whole.to_string(),
            },
        );
    }
    if sent.is_empty() {
        return Ok(true);
    }
    now.parts.truncate(first);
    now.parts
        .extend(sent.iter().map(|blob| blob.hash.to_string()));
    let saved = serde_json::to_string(&now)?;
    let events = (first..)
        .zip(sent)
        .map(|(part, blob)| {
            Event::Files(FilesEvent::SessionStored {
                task: id,
                session: task.session(),
                part: u32::try_from(part).unwrap_or(u32::MAX),
                blob,
            })
        })
        .collect();
    shared
        .store
        .append_with_meta(events, vec![(meta_key(id), saved)])
        .await?;
    Ok(true)
}

/// Sends `file`'s bytes in `range` as parts that each start with a header.
async fn send_file(
    shared: &Shared,
    server: &ServerSession,
    file: (&str, &Path),
    range: (u64, u64),
) -> Result<Parts, FilesError> {
    let (name, path) = file;
    let limit = shared.files.file_limit(server).await;
    let ranges = {
        let target = path.to_owned();
        let plain = blobs::plain_limit(limit).map(|limit| limit.saturating_sub(HEADER_ROOM));
        disk::blocking(move || pieces(&target, range.0, range.1, plain))
            .await?
            .map_err(|error| FilesError::disk("read", path, error))?
    };
    let Some(ranges) = ranges else {
        return Ok(Parts::TooLarge);
    };
    let directory = {
        let data = shared.layout.data().to_owned();
        disk::blocking(move || disk::staging(&data)).await??
    };
    let mut sent = Vec::new();
    for (from, to) in ranges {
        let mut staged = Staged::default();
        let framed = staged.add(disk::temporary_in(&directory));
        let copy = staged.add(disk::temporary_in(&directory));
        let header = serde_json::to_vec(&Header {
            file: name.to_owned(),
            at: from,
        })?;
        let (hash, size) = {
            let (source, framed, copy) = (path.to_owned(), framed.clone(), copy.clone());
            disk::blocking(move || {
                frame(&source, (from, to), header, &framed)?;
                let length = fs::metadata(&framed)?.len();
                disk::copy_range(&framed, 0, length, &copy)
            })
            .await?
            .map_err(|error| FilesError::disk("copy", path, error))?
        };
        let outgoing = Outgoing {
            hash,
            size,
            relative: copy.strip_prefix(&directory).unwrap_or(&copy).to_owned(),
            root: directory.clone(),
        };
        match blobs::send_sealed_one(server, limit, shared.layout.data(), outgoing).await? {
            Sealed::Stored(seal) => sent.push(BlobRef {
                hash,
                size,
                seal: Some(seal),
            }),
            Sealed::TooLarge => return Ok(Parts::TooLarge),
            Sealed::Left => return Ok(Parts::Left),
        }
    }
    Ok(Parts::Done(sent))
}

/// Writes `header`, a line break and `source`'s bytes in `range` to `framed`.
/// Blocks.
fn frame(source: &Path, range: (u64, u64), mut header: Vec<u8>, framed: &Path) -> io::Result<()> {
    let mut from = disk::open_nofollow(source)?;
    io::Seek::seek(&mut from, io::SeekFrom::Start(range.0))?;
    header.push(b'\n');
    let mut file = disk::create_private(framed)?;
    file.write_all(&header)?;
    io::copy(&mut from.take(range.1 - range.0), &mut file)?;
    Ok(())
}

/// Moves each of the `rebuilt` files, by its name in `task`'s session, to its
/// place below `data`. Returns what this Machine then holds of them. Blocks.
///
/// # Errors
///
/// A [`FilesError`] when a file can't be read or placed.
fn install(
    data: &Path,
    task: &Task,
    rebuilt: BTreeMap<String, PathBuf>,
) -> Result<BTreeMap<String, HeldFile>, FilesError> {
    let mut written = BTreeMap::new();
    for (name, rebuilt) in rebuilt {
        let path = restored_file(data, task.session(), Path::new(&name)).ok_or_else(broken_part)?;
        let relative = path.strip_prefix(data).map_err(|_| broken_part())?;
        let inspected = inspect(&rebuilt, None)
            .map_err(|error| FilesError::disk("read", &rebuilt, error))?
            .ok_or_else(broken_part)?;
        disk::place_inside(data, relative)?;
        disk::install_staged(&rebuilt, data, relative)?;
        written.insert(
            name,
            HeldFile {
                bytes: inspected.complete,
                hash: inspected.whole.to_string(),
            },
        );
    }
    Ok(written)
}

/// Fetches `log` for `task` from `server` into `shared`'s local data folder.
/// Returns success with all files installed where Muse Code resumes them
/// and Held updated, or without writes when the files already hold the log.
///
/// # Errors
///
/// A [`FilesError`] when a part can't be fetched or a file can't be written.
pub(super) async fn prepare(
    shared: &Shared,
    server: &ServerSession,
    task: &Task,
    log: &SessionParts,
) -> Result<(), FilesError> {
    let id = task.id();
    let session = task.session().to_string();
    let data = shared
        .layout
        .prepare_muse_state(id)
        .await
        .map_err(|error| FilesError::disk("write", &shared.layout.muse_state(id), error))?;
    let log_hashes = hashes_of(&log.parts);
    let held = read_held(shared, id)
        .await?
        .filter(|held| held.session == session);
    let found = inspected(&data, task, held.as_ref()).await?;
    let intact = held.as_ref().is_some_and(|held| {
        held.files.keys().all(|name| {
            found
                .iter()
                .any(|(found, _, inspected)| found == name && inspected.prefix_matches)
        })
    });
    if intact && held.as_ref().is_some_and(|held| held.parts == log_hashes) {
        return Ok(());
    }
    let start = held
        .as_ref()
        .filter(|held| intact && log_hashes.starts_with(&held.parts))
        .map_or(0, |held| held.parts.len());
    let mut files = held
        .filter(|_| start > 0)
        .map(|held| held.files)
        .unwrap_or_default();
    let directory = {
        let data = shared.layout.data().to_owned();
        disk::blocking(move || disk::staging(&data)).await??
    };
    let mut staged = Staged::default();
    let mut rebuilt = BTreeMap::new();
    for part in log.parts.iter().skip(start) {
        let mut downloaded = Staged::default();
        let download = downloaded.add(disk::temporary_in(&directory));
        blobs::fetch_sealed(server, part, Some(id), &download).await?;
        let candidate = staged.add(disk::temporary_in(&directory));
        let (data, task, mut pending) = (data.clone(), task.clone(), rebuilt);
        rebuilt = disk::blocking(move || {
            put_back(&data, &task, &download, &candidate, &mut pending)?;
            Ok::<_, FilesError>(pending)
        })
        .await??;
    }
    let task = task.clone();
    let written = disk::blocking(move || install(&data, &task, rebuilt)).await??;
    files.extend(written);
    let saved = serde_json::to_string(&Held {
        session,
        parts: log_hashes,
        files,
    })?;
    shared
        .store
        .append_with_meta(Vec::new(), vec![(meta_key(id), saved)])
        .await?;
    Ok(())
}

/// Returns the error for a malformed header, invalid path or missing prefix.
fn broken_part() -> FilesError {
    FilesError::Unsafe("The Sync server sent a Muse Code session part that isn't one.".into())
}

/// Replays `download` for `task` under `data` into `pending`, using `candidate`
/// for a newly seen name. Seeds only its required local prefix and returns
/// success after appending the part; rejects unsafe names, links and gaps.
fn put_back(
    data: &Path,
    task: &Task,
    download: &Path,
    candidate: &Path,
    pending: &mut BTreeMap<String, PathBuf>,
) -> Result<(), FilesError> {
    let bytes = fs::read(download).map_err(|error| FilesError::disk("read", download, error))?;
    let mut parts = bytes.splitn(2, |byte| *byte == b'\n');
    let (Some(header), Some(part)) = (parts.next(), parts.next()) else {
        return Err(broken_part());
    };
    let header: Header = serde_json::from_slice(header).map_err(|_| broken_part())?;
    let path =
        restored_file(data, task.session(), Path::new(&header.file)).ok_or_else(broken_part)?;
    let disk_error = |error| FilesError::disk("replay", &path, error);
    let mut file = if let Some(rebuilt) = pending.get(&header.file) {
        fs::OpenOptions::new()
            .write(true)
            .open(rebuilt)
            .map_err(disk_error)?
    } else {
        let mut file = disk::create_private(candidate).map_err(disk_error)?;
        if header.at > 0 {
            let mut source = disk::open_source(data, &path)
                .map_err(disk_error)?
                .take(header.at);
            io::copy(&mut source, &mut file).map_err(disk_error)?;
        }
        pending.insert(header.file.clone(), candidate.to_owned());
        file
    };
    if file.metadata().map_err(disk_error)?.len() < header.at {
        return Err(broken_part());
    }
    file.set_len(header.at).map_err(disk_error)?;
    file.seek(io::SeekFrom::Start(header.at))
        .map_err(disk_error)?;
    file.write_all(part).map_err(disk_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_is_unsafe_and_leaves_the_local_log_unchanged() {
        let data = tempfile::tempdir().unwrap();
        let task = Task::new(
            TaskId::from_uuid(uuid::Uuid::from_u128(43)),
            concierge_core::SessionId::from_uuid(uuid::Uuid::from_u128(1043)),
            concierge_core::Access::new(concierge_core::AccessLevel::FolderAccess),
            concierge_core::ApprovalMode::Ask,
        );
        let name = format!("2026/12/31/{}/session.jsonl", task.session());
        let local = data.path().join("muse/sessions").join(&name);
        fs::create_dir_all(local.parent().unwrap()).unwrap();
        fs::write(&local, b"a\n").unwrap();
        let download = data.path().join("part");
        let mut bytes = serde_json::to_vec(&Header { file: name, at: 3 }).unwrap();
        bytes.extend_from_slice(b"\nb\n");
        fs::write(&download, bytes).unwrap();
        let result = put_back(
            data.path(),
            &task,
            &download,
            &data.path().join("staged"),
            &mut BTreeMap::new(),
        );
        assert!(matches!(result, Err(FilesError::Unsafe(_))));
        assert_eq!(fs::read(&local).unwrap(), b"a\n");
    }
}
