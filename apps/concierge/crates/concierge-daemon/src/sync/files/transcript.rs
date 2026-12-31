//! A Task's Claude Code transcript as the Sync server holds it (ADR 0074).
//!
//! The transcript is `<session>.jsonl` in the entry of the directory
//! `claude` ran in under `~/.claude/projects`. A Codex Task's is the rollout
//! Codex keeps for its thread, `rollout-<time>-<thread>.jsonl` in a date
//! directory under `$CODEX_HOME/sessions` (ADR 0087). A Pi Task's is its
//! session file, `<time>_<session>.jsonl` in the session's own directory
//! under Pi's `sessions` (ADR 0089). When a turn ends, what was
//! appended to it goes up as the next part; when a turn starts here, the
//! parts since the last part 0 are put together and written where this
//! Machine's `claude` looks for them. The bytes are never rewritten.
//!
//! The store's meta keeps, per Task, what this Machine's file is made of:
//! how many of its bytes are on the server, their hash, and the parts they
//! make up.
//!
//! The entry `claude` keeps the file in is a directory it can write in, so
//! the file is opened without following a link and an entry that is a link
//! is refused. A link anywhere from `sessions` down to a rollout's or a Pi
//! session's directory is refused the same way.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use concierge_core::{Harness, Task, TaskId};
use concierge_event::{BlobHash, BlobRef, Event, FilesEvent};
use concierge_store::SessionParts;
use ensemblr_codex::rollout_path;
pub(crate) use ensemblr_codex::sessions_directory as codex_sessions;
use ensemblr_pi::{find_session_file as find_pi_session, session_file_name as pi_file_name};
use ensemblr_sync::files::parts::{
    self, Held, Inspected, Staged, ToFill, ToSend, Written, inspect, pieces, refuse_links,
    what_to_fill, what_to_send,
};

mod muse;

use super::blobs::{self, Outgoing, Sealed};
use super::disk;
use super::error::FilesError;
use crate::layout::Layout;
use crate::registry::Shared;
use crate::sync::ServerSession;

/// The meta key, with the Task's id after it, that says what this Machine's
/// transcript file is made of.
const META_PREFIX: &str = "session-sync:";

fn meta_key(task: TaskId) -> String {
    format!("{META_PREFIX}{task}")
}

/// Where Pi keeps its sessions, below its home directory.
const SESSIONS: &str = "sessions";

/// Where the file of a transcript is on this Machine, and the outermost
/// directory in which a link is refused.
#[derive(Debug, Clone)]
struct Place {
    path: PathBuf,
    root: PathBuf,
}

/// Where `task`'s transcript is on this Machine: for Claude Code, in the
/// entry of the directory its `claude` runs in; for Codex, its thread's
/// rollout; for Pi, its session's file.
#[cfg(test)]
pub(super) fn transcript_path(shared: &Shared, task: &Task) -> PathBuf {
    place_in(&shared.layout, &codex_home(shared), &pi_home(shared), task).path
}

/// [`transcript_path`] with the directory a link is refused from. Looks in
/// the directory for a Codex rollout or a Pi session, so it runs off the
/// async threads.
async fn locate(shared: &Shared, task: &Task) -> Result<Place, FilesError> {
    let (layout, codex, pi, task) = (
        shared.layout.clone(),
        codex_home(shared),
        pi_home(shared),
        task.clone(),
    );
    disk::blocking(move || place_in(&layout, &codex, &pi, &task)).await
}

/// Returns `task`'s transcript path and link boundary using `layout` and the
/// supplied `codex_home` and `pi_home` state directories.
fn place_in(layout: &Layout, codex_home: &Path, pi_home: &Path, task: &Task) -> Place {
    match task.harness() {
        Harness::Muse => {
            let data = layout.muse_state(task.id());
            let root = data.join("muse/sessions");
            let path = ensemblr_muse::session_files(&data, task.session())
                .ok()
                .and_then(|files| files.into_iter().next())
                .map_or_else(|| root.join("session.jsonl"), |(_, path)| path);
            Place { path, root }
        }
        Harness::ClaudeCode => {
            let entry = layout.claude_entry(&layout.working_directory(task));
            Place {
                path: entry.join(format!("{}.jsonl", task.session())),
                root: entry,
            }
        }
        Harness::Codex => {
            let sessions = codex_sessions(codex_home);
            Place {
                path: rollout_path(&sessions, task.session()),
                root: sessions,
            }
        }
        Harness::Pi => {
            let directory = ensemblr_pi::session_directory(pi_home, task.session());
            Place {
                path: find_pi_session(&directory, task.session())
                    .unwrap_or_else(|| directory.join(pi_file_name(None, task.session()))),
                root: pi_home.join(SESSIONS),
            }
        }
    }
}

/// Codex's home directory: the `CODEX_HOME` the sandbox is given, or
/// `~/.codex`.
pub(crate) fn codex_home(shared: &Shared) -> PathBuf {
    shared
        .codex
        .as_ref()
        .and_then(|backend| backend.codex().home_directory())
        .map_or_else(|| shared.layout.home().join(".codex"), PathBuf::from)
}

/// Pi's home directory: the one the daemon's `pi` keeps its sessions in,
/// or `~/.pi/agent` on a Machine without `pi` (ADR 0089).
pub(crate) fn pi_home(shared: &Shared) -> PathBuf {
    shared.pi.as_ref().map_or_else(
        || shared.layout.home().join(".pi/agent"),
        |backend| backend.pi_home().to_owned(),
    )
}

/// What this Machine says its file is made of, if it says.
async fn read_held(shared: &Shared, task: TaskId) -> Result<Option<Held>, FilesError> {
    let saved = shared.store.meta(&meta_key(task)).await?;
    Ok(saved.and_then(|saved| match serde_json::from_str(&saved) {
        Ok(held) => Some(held),
        Err(error) => {
            tracing::warn!(%task, %error, "couldn't read what a transcript is made of");
            None
        }
    }))
}

fn hashes_of(parts: &[BlobRef]) -> Vec<String> {
    parts.iter().map(|part| part.hash.to_string()).collect()
}

/// Sends what was appended to `task`'s transcript, or all of it when it
/// doesn't continue what is on the server, as parts, and records them. What
/// is appended is one part, unless it is larger than the server takes in a
/// file: then it is cut at line breaks into as many parts as it takes.
///
/// # Errors
///
/// A [`FilesError`]; a transcript with a line too large for the server is
/// logged and left. `Ok(false)` when a part was left for later, the Account
/// being full or locked.
pub(super) async fn upload(
    shared: &Shared,
    server: &ServerSession,
    task: &Task,
) -> Result<bool, FilesError> {
    upload_resending(shared, server, task, &HashSet::new()).await
}

/// [`upload`], sending the whole transcript again when a part the log names
/// is a blob in `stale`, which the server lacks: a move's, back to an
/// Account that never held it.
///
/// With no part held here, what goes is the whole file, as part 0. Returns as
/// [`upload`] does.
///
/// # Errors
///
/// As [`upload`].
pub(super) async fn upload_resending(
    shared: &Shared,
    server: &ServerSession,
    task: &Task,
    stale: &HashSet<BlobHash>,
) -> Result<bool, FilesError> {
    if task.harness() == Harness::Muse {
        return muse::upload(shared, server, task, stale).await;
    }
    let id = task.id();
    let session = task.session().to_string();
    let Place { path, root } = locate(shared, task).await?;
    if task.harness() != Harness::ClaudeCode {
        let entry = path.parent().map_or_else(|| root.clone(), Path::to_owned);
        disk::blocking(move || refuse_links(&root, &entry))
            .await?
            .map_err(|error| FilesError::disk("read", &path, error))?;
    }
    let held = read_held(shared, id).await?;
    let log: Option<SessionParts> = shared
        .store
        .read(move |reader| reader.session_parts(id))
        .await?;
    let lacking = log.as_ref().is_some_and(|log| {
        log.parts
            .iter()
            .any(|part| part.seal.is_some_and(|seal| stale.contains(&seal.name)))
    });
    let held = held.filter(|_| !lacking);
    let log_hashes = log
        .as_ref()
        .map(|log| hashes_of(&log.parts))
        .unwrap_or_default();
    let inspected = inspect_held(&path, held.as_ref()).await?;
    let Some(inspected) = inspected else {
        return Ok(true);
    };
    let (from, part) = match what_to_send(held.as_ref(), &session, &log_hashes, &inspected) {
        ToSend::Nothing => return Ok(true),
        ToSend::Append { from, part } => (from, part),
        ToSend::Whole => (0, 0),
    };
    let limit = shared.files.file_limit(server).await;
    let sent = match send_parts(shared, server, &path, (from, inspected.complete), limit).await? {
        Parts::Done(sent) => sent,
        Parts::TooLarge => {
            tracing::warn!(task = %id, "a line of the transcript is too large for the Sync server, so it stays here");
            return Ok(true);
        }
        Parts::Left => return Ok(false),
    };
    let mut parts = if part == 0 {
        Vec::new()
    } else {
        held.map(|held| held.parts).unwrap_or_default()
    };
    parts.extend(sent.iter().map(|blob| blob.hash.to_string()));
    let now = Held {
        session,
        bytes: inspected.complete,
        hash: inspected.whole.to_string(),
        parts,
    };
    let saved = serde_json::to_string(&now)?;
    let events = (part..)
        .zip(sent)
        .map(|(part, blob)| {
            Event::Files(FilesEvent::SessionStored {
                task: id,
                session: task.session(),
                part,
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

/// What came of sending the parts of a transcript.
#[derive(Debug)]
enum Parts {
    /// All of them are on the server: their hashes and sizes, in order.
    Done(Vec<BlobRef>),
    /// A line is longer than the server takes in a file, so no piece can
    /// hold it.
    TooLarge,
    /// A part couldn't be sent for a reason of its own, such as the Account
    /// being full; the next turn's end tries again.
    Left,
}

/// Sends the bytes of the transcript at `path` from `range.0` up to
/// `range.1`, as one blob, or as one for each piece that fits under `limit`
/// once encrypted.
/// Nothing is recorded: the parts are all on the server or none is reported.
async fn send_parts(
    shared: &Shared,
    server: &ServerSession,
    path: &Path,
    range: (u64, u64),
    limit: Option<u64>,
) -> Result<Parts, FilesError> {
    let ranges = {
        let target = path.to_owned();
        let plain = blobs::plain_limit(limit);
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
        let copy = staged.add(disk::temporary_in(&directory));
        let (hash, size) = {
            let (source, copy) = (path.to_owned(), copy.clone());
            disk::blocking(move || disk::copy_range(&source, from, to, &copy))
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

/// Reads the transcript at `path` against `held`, what this Machine sent of
/// it, off the async threads. Returns what it found, or `None` when there is
/// no file.
///
/// # Errors
///
/// A [`FilesError`] when the file can't be read or the pass is stopping.
async fn inspect_held(path: &Path, held: Option<&Held>) -> Result<Option<Inspected>, FilesError> {
    let asked = held.map(|held| (held.bytes, held.hash.clone()));
    let target = path.to_owned();
    disk::blocking(move || {
        inspect(
            &target,
            asked.as_ref().map(|(bytes, hash)| (*bytes, hash.as_str())),
        )
    })
    .await?
    .map_err(|error| FilesError::disk("read", path, error))
}

/// Puts the log's transcript of `task` where this Machine's `claude` looks
/// for it, when the file there isn't it. Nothing for a Task whose
/// transcript was never sent.
///
/// # Errors
///
/// A [`FilesError`] when a part can't be fetched or the file can't be
/// written.
pub(super) async fn prepare(
    shared: &Shared,
    server: &ServerSession,
    task: &Task,
) -> Result<(), FilesError> {
    let id = task.id();
    let Some(log) = shared
        .store
        .read(move |reader| reader.session_parts(id))
        .await?
    else {
        return Ok(());
    };
    let session = task.session().to_string();
    if log.session != task.session() {
        tracing::warn!(task = %id, "the transcript the log has isn't of the Task's session; leaving it");
        return Ok(());
    }
    if task.harness() == Harness::Muse {
        return muse::prepare(shared, server, task, &log).await;
    }
    let Place { path, root } = locate(shared, task).await?;
    let log_hashes = hashes_of(&log.parts);
    let held = read_held(shared, id).await?;
    let inspected = inspect_held(&path, held.as_ref()).await?;
    let fill = what_to_fill(
        held.as_ref(),
        &session,
        &log_hashes,
        inspected.is_some(),
        inspected.is_some_and(|inspected| inspected.prefix_matches),
        inspected.map_or(0, |inspected| inspected.length),
    );
    let first = match fill {
        ToFill::Nothing => return Ok(()),
        ToFill::Append { from } => from,
        ToFill::Rewrite => 0,
    };
    let mut staged = Staged::default();
    let directory = {
        let data = shared.layout.data().to_owned();
        disk::blocking(move || disk::staging(&data)).await??
    };
    let mut downloads = Vec::new();
    for part in log.parts.iter().skip(first) {
        let destination = staged.add(disk::temporary_in(&directory));
        blobs::fetch_sealed(server, part, Some(id), &destination).await?;
        downloads.push(destination);
    }
    let entry = path
        .parent()
        .map_or_else(|| shared.layout.claude_projects(), Path::to_owned);
    let path = put_back_at(task, path, &entry, inspected.is_some(), downloads.first()).await?;
    let written = {
        let (target, entry) = (path.clone(), entry.clone());
        disk::blocking(move || {
            write_transcript(
                &target,
                (&root, &entry),
                &downloads,
                matches!(fill, ToFill::Append { .. }),
            )
        })
        .await?
        .map_err(|error| FilesError::disk("write", &path, error))?
    };
    let now = Held {
        session,
        bytes: written.bytes,
        hash: written.hash.to_string(),
        parts: log_hashes,
    };
    let saved = serde_json::to_string(&now)?;
    shared
        .store
        .append_with_meta(Vec::new(), vec![(meta_key(id), saved)])
        .await?;
    Ok(())
}

/// Where the transcript at `path` in `entry` is written: there, unless it is
/// a Pi session this Machine doesn't have (`found` is false), which is put
/// back under the name it was made with, from the header in the `first`
/// part.
async fn put_back_at(
    task: &Task,
    path: PathBuf,
    entry: &Path,
    found: bool,
    first: Option<&PathBuf>,
) -> Result<PathBuf, FilesError> {
    if found || task.harness() != Harness::Pi {
        return Ok(path);
    }
    let (first, session) = (first.cloned(), task.session());
    let name = disk::blocking(move || pi_file_name(first.as_deref(), session)).await?;
    Ok(entry.join(name))
}

/// Writes `parts`, in order, into the transcript at `path`: after what is
/// there when `append`, and as the whole of it, through a temporary file
/// in `entry` that is renamed into place, when not. `places` are `root`,
/// where a link is refused from, and `entry`, the directory of the file.
/// Blocks.
fn write_transcript(
    path: &Path,
    places: (&Path, &Path),
    parts: &[PathBuf],
    append: bool,
) -> io::Result<Written> {
    parts::write(path, places, parts, append, disk::TEMPORARY_PREFIX)
}

#[cfg(test)]
mod tests;
