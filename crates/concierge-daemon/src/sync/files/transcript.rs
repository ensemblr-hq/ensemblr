//! A Task's Claude Code transcript as the Sync server holds it (ADR 0074).
//!
//! The transcript is `<session>.jsonl` in the entry of the directory
//! `claude` ran in under `~/.claude/projects`. A Codex Task's is the rollout
//! Codex keeps for its thread, `rollout-<time>-<thread>.jsonl` in a date
//! directory under `$CODEX_HOME/sessions` (ADR 0087). When a turn ends, what was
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
//! is refused. A link anywhere from `sessions` down to a rollout's directory
//! is refused the same way.

use std::fs::{self, File};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use chrono::DateTime;
use concierge_core::{Harness, SessionId, Task, TaskId};
use concierge_event::{BlobHash, BlobHasher, BlobRef, Event, FilesEvent};
use concierge_store::SessionParts;
use serde::{Deserialize, Serialize};

use super::blobs::{self, Outgoing, Sent};
use super::disk;
use super::error::FilesError;
use crate::layout::Layout;
use crate::registry::Shared;
use crate::sync::ServerSession;

/// The meta key, with the Task's id after it, that says what this Machine's
/// transcript file is made of.
const META_PREFIX: &str = "session-sync:";

/// How many bytes one read takes.
const CHUNK: usize = 64 * 1024;

/// What this Machine's transcript file is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Held {
    /// The Claude Code session it belongs to.
    session: String,
    /// How many bytes from its start are the parts.
    bytes: u64,
    /// The hash of those bytes.
    hash: String,
    /// The parts they are made of, by hash, in order.
    parts: Vec<String>,
}

fn meta_key(task: TaskId) -> String {
    format!("{META_PREFIX}{task}")
}

/// Where Codex keeps its rollouts, below its home directory.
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
/// rollout.
#[cfg(test)]
pub(super) fn transcript_path(shared: &Shared, task: &Task) -> PathBuf {
    place_in(&shared.layout, &codex_home(shared), task).path
}

/// [`transcript_path`] with the directory a link is refused from. Looks in
/// the directory for a Codex rollout, so it runs off the async threads.
async fn locate(shared: &Shared, task: &Task) -> Result<Place, FilesError> {
    let (layout, codex, task) = (shared.layout.clone(), codex_home(shared), task.clone());
    disk::blocking(move || place_in(&layout, &codex, &task)).await
}

fn place_in(layout: &Layout, codex_home: &Path, task: &Task) -> Place {
    match task.harness() {
        Harness::ClaudeCode => {
            let entry = layout.claude_entry(&layout.working_directory(task));
            Place {
                path: entry.join(format!("{}.jsonl", task.session())),
                root: entry,
            }
        }
        Harness::Codex => {
            let sessions = codex_home.join(SESSIONS);
            Place {
                path: rollout_path(&sessions, task.session()),
                root: sessions,
            }
        }
    }
}

/// Codex's home directory: the `CODEX_HOME` the sandbox is given, or
/// `~/.codex`.
fn codex_home(shared: &Shared) -> PathBuf {
    shared
        .codex
        .as_ref()
        .and_then(|backend| backend.codex().home_directory())
        .map_or_else(|| shared.layout.home().join(".codex"), PathBuf::from)
}

/// The rollout of `session` under `sessions`: the one that is there, found
/// by the thread id its name ends with, else where one is put back.
fn rollout_path(sessions: &Path, session: SessionId) -> PathBuf {
    find_rollout(sessions, &session.to_string())
        .unwrap_or_else(|| restored_rollout(sessions, session))
}

/// The rollout in `sessions/<year>/<month>/<day>` whose name ends with
/// `-<thread>.jsonl`. Links aren't looked through.
fn find_rollout(sessions: &Path, thread: &str) -> Option<PathBuf> {
    let suffix = format!("-{thread}.jsonl");
    let directories = |parent: &Path| -> Vec<PathBuf> {
        fs::read_dir(parent)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect()
    };
    directories(sessions)
        .iter()
        .flat_map(|year| directories(year))
        .flat_map(|month| directories(&month))
        .find_map(|day| {
            fs::read_dir(day)
                .ok()?
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
                .find(|entry| {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    name.starts_with("rollout-") && name.ends_with(&suffix)
                })
                .map(|entry| entry.path())
        })
}

/// Where a rollout of `session` that isn't on this Machine is put: Codex
/// finds a rollout by the thread id its name ends with, wherever it is
/// under `sessions`, so the date is the one Codex gave it when its id (a
/// `UUIDv7`) was made, or a fixed one when the id has no time.
fn restored_rollout(sessions: &Path, session: SessionId) -> PathBuf {
    let uuid = session.uuid();
    let made = uuid
        .get_timestamp()
        .filter(|_| uuid.get_version_num() == 7)
        .and_then(|timestamp| {
            let (seconds, _) = timestamp.to_unix();
            DateTime::from_timestamp(i64::try_from(seconds).ok()?, 0)
        })
        .unwrap_or(DateTime::UNIX_EPOCH);
    sessions
        .join(made.format("%Y/%m/%d").to_string())
        .join(format!(
            "rollout-{}-{session}.jsonl",
            made.format("%Y-%m-%dT%H-%M-%S")
        ))
}

/// Fails when `root`, or a directory between it and `entry`, is a link.
fn refuse_links(root: &Path, entry: &Path) -> io::Result<()> {
    disk::refuse_link(root)?;
    let mut at = root.to_owned();
    for part in entry
        .strip_prefix(root)
        .unwrap_or(Path::new(""))
        .components()
    {
        at.push(part);
        disk::refuse_link(&at)?;
    }
    Ok(())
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

/// What a read of the transcript file found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Inspected {
    /// How long the file is.
    length: u64,
    /// How many of its bytes end at the last line break: only whole lines
    /// go up.
    complete: u64,
    /// Whether the bytes this Machine says are on the server are still the
    /// start of the file.
    prefix_matches: bool,
    /// The hash of the whole lines.
    whole: BlobHash,
}

/// Reads the transcript at `path`: `None` when it isn't there. `held` is
/// how many bytes of its start this Machine says are on the server, and
/// their hash. Blocks.
fn inspect(path: &Path, held: Option<(u64, &str)>) -> io::Result<Option<Inspected>> {
    let mut file = match disk::open_nofollow(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let length = file.metadata()?.len();
    let complete = last_line_break(&mut file, length)?;
    file.seek(SeekFrom::Start(0))?;
    let mut hasher = BlobHasher::new();
    let mut prefix_matches = false;
    let mut read = 0;
    if let Some((bytes, hash)) = held
        && bytes > 0
        && bytes <= complete
    {
        read = disk::feed(&mut hasher, &mut file, bytes)?;
        prefix_matches = read == bytes && hasher.clone().finish().to_string() == hash;
    }
    read += disk::feed(&mut hasher, &mut file, complete - read)?;
    debug_assert!(read <= complete);
    Ok(Some(Inspected {
        length,
        complete,
        prefix_matches,
        whole: hasher.finish(),
    }))
}

/// How many of the `length` bytes of `file` end at the last line break, 0
/// when there is none.
fn last_line_break(file: &mut File, length: u64) -> io::Result<u64> {
    Ok(line_break_in(file, 0, length)?.unwrap_or(0))
}

/// Where the last line break in the bytes of `file` from `start` up to
/// `end` ends, as an offset from the start of the file, or `None` when
/// there is no line break in them.
fn line_break_in(file: &mut File, start: u64, end: u64) -> io::Result<Option<u64>> {
    let mut chunk = Vec::with_capacity(CHUNK);
    let mut stop = end;
    while stop > start {
        let from = stop.saturating_sub(CHUNK as u64).max(start);
        file.seek(SeekFrom::Start(from))?;
        disk::read_chunk(file, stop - from, &mut chunk)?;
        if let Some(position) = chunk.iter().rposition(|byte| *byte == b'\n') {
            return Ok(Some(from + position as u64 + 1));
        }
        stop = from;
    }
    Ok(None)
}

/// Where the parts that make up the bytes of the file at `path` from
/// `from` up to `complete` begin and end, in order. One piece, unless the
/// server takes no more than `limit` bytes in a file: then each ends at a
/// line break so that it fits. `None` when a line is longer than the limit,
/// which no part can hold.
fn pieces(
    path: &Path,
    from: u64,
    complete: u64,
    limit: Option<u64>,
) -> io::Result<Option<Vec<(u64, u64)>>> {
    let Some(limit) = limit.filter(|limit| *limit > 0) else {
        return Ok(Some(vec![(from, complete)]));
    };
    if complete.saturating_sub(from) <= limit {
        return Ok(Some(vec![(from, complete)]));
    }
    let mut file = disk::open_nofollow(path)?;
    let mut ranges = Vec::new();
    let mut start = from;
    while start < complete {
        let reach = start.saturating_add(limit).min(complete);
        let end = if reach == complete {
            complete
        } else {
            match line_break_in(&mut file, start, reach)? {
                Some(end) => end,
                None => return Ok(None),
            }
        };
        ranges.push((start, end));
        start = end;
    }
    Ok(Some(ranges))
}

/// What a turn's end sends of the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToSend {
    /// Nothing is new.
    Nothing,
    /// What follows the first `from` bytes, as part number `part`.
    Append { from: u64, part: u32 },
    /// The whole file, as part 0.
    Whole,
}

/// What to send of a file read as `inspected` when this Machine says it
/// holds `held` and the log's parts are `log`.
///
/// What was appended goes as the part after the ones this Machine's file
/// holds. When the log has more parts than that, because another Machine
/// sent one while this Machine's turn ran, this part takes a number the log
/// has: the part that was first stays, this one is dropped, and the next
/// turn here writes the log's transcript back (ADR 0074). The whole file
/// as part 0 would start the transcript over and erase the other turn.
fn what_to_send(
    held: Option<&Held>,
    session: &str,
    log: &[String],
    inspected: &Inspected,
) -> ToSend {
    if inspected.complete == 0 {
        return ToSend::Nothing;
    }
    match held {
        Some(held)
            if held.session == session
                && !held.parts.is_empty()
                && log.starts_with(&held.parts)
                && inspected.prefix_matches =>
        {
            if inspected.complete > held.bytes {
                ToSend::Append {
                    from: held.bytes,
                    part: u32::try_from(held.parts.len()).unwrap_or(u32::MAX),
                }
            } else {
                ToSend::Nothing
            }
        }
        _ => ToSend::Whole,
    }
}

/// Files made while sending or putting together, removed when this goes.
#[derive(Debug, Default)]
struct Staged(Vec<PathBuf>);

impl Staged {
    fn add(&mut self, path: PathBuf) -> PathBuf {
        self.0.push(path.clone());
        path
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        for path in &self.0 {
            // Gone already, or kept for the next start to find.
            let _ = fs::remove_file(path);
        }
    }
}

/// Sends what was appended to `task`'s transcript, or all of it when it
/// doesn't continue what is on the server, as parts, and records them. What
/// is appended is one part, unless it is larger than the server takes in a
/// file: then it is cut at line breaks into as many parts as it takes.
///
/// # Errors
///
/// A [`FilesError`]; a transcript with a line too large for the server is
/// logged and left.
pub(super) async fn upload(
    shared: &Shared,
    server: &ServerSession,
    task: &Task,
) -> Result<(), FilesError> {
    let id = task.id();
    let session = task.session().to_string();
    let Place { path, root } = locate(shared, task).await?;
    if task.harness() == Harness::Codex {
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
    let log_hashes = log
        .as_ref()
        .map(|log| hashes_of(&log.parts))
        .unwrap_or_default();
    let asked = held.as_ref().map(|held| (held.bytes, held.hash.clone()));
    let inspected = {
        let target = path.clone();
        disk::blocking(move || {
            inspect(
                &target,
                asked.as_ref().map(|(bytes, hash)| (*bytes, hash.as_str())),
            )
        })
        .await?
        .map_err(|error| FilesError::disk("read", &path, error))?
    };
    let Some(inspected) = inspected else {
        return Ok(());
    };
    let (from, part) = match what_to_send(held.as_ref(), &session, &log_hashes, &inspected) {
        ToSend::Nothing => return Ok(()),
        ToSend::Append { from, part } => (from, part),
        ToSend::Whole => (0, 0),
    };
    let limit = shared.files.file_limit(server).await;
    let sent = match send_parts(shared, server, &path, (from, inspected.complete), limit).await? {
        Parts::Done(sent) => sent,
        Parts::TooLarge => {
            tracing::warn!(task = %id, "a line of the transcript is too large for the Sync server, so it stays here");
            return Ok(());
        }
        Parts::Left => return Ok(()),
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
    Ok(())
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
/// `range.1`, as one blob, or as one for each piece that fits under `limit`.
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
        disk::blocking(move || pieces(&target, range.0, range.1, limit))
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
            path: copy,
        };
        match blobs::send_one(server, limit, outgoing).await? {
            Sent::Stored => sent.push(BlobRef { hash, size }),
            Sent::TooLarge => return Ok(Parts::TooLarge),
            Sent::Left => return Ok(Parts::Left),
        }
    }
    Ok(Parts::Done(sent))
}

/// What a turn's start does to the transcript file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToFill {
    /// It holds what the log has.
    Nothing,
    /// It holds the log's first `from` parts and nothing else: append the
    /// rest.
    Append { from: usize },
    /// Write the log's transcript, replacing the file.
    Rewrite,
}

/// What this Machine's file, which is `length` bytes long and starts with
/// the bytes it says are on the server when `prefix_matches`, needs to be
/// the log's transcript.
fn what_to_fill(
    held: Option<&Held>,
    session: &str,
    log: &[String],
    exists: bool,
    prefix_matches: bool,
    length: u64,
) -> ToFill {
    let Some(held) = held else {
        return ToFill::Rewrite;
    };
    if !exists || held.session != session || !prefix_matches {
        return ToFill::Rewrite;
    }
    if held.parts == log {
        return ToFill::Nothing;
    }
    if log.starts_with(&held.parts) && length == held.bytes {
        ToFill::Append {
            from: held.parts.len(),
        }
    } else {
        ToFill::Rewrite
    }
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
    let Place { path, root } = locate(shared, task).await?;
    let log_hashes = hashes_of(&log.parts);
    let held = read_held(shared, id).await?;
    let asked = held.as_ref().map(|held| (held.bytes, held.hash.clone()));
    let inspected = {
        let target = path.clone();
        disk::blocking(move || {
            inspect(
                &target,
                asked.as_ref().map(|(bytes, hash)| (*bytes, hash.as_str())),
            )
        })
        .await?
        .map_err(|error| FilesError::disk("read", &path, error))?
    };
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
        blobs::fetch_for_task(server, &part.hash, id, &destination).await?;
        downloads.push(destination);
    }
    let entry = path
        .parent()
        .map_or_else(|| shared.layout.claude_projects(), Path::to_owned);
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

/// What a transcript file is after it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Written {
    bytes: u64,
    hash: BlobHash,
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
    let (root, entry) = places;
    refuse_links(root, entry)?;
    disk::private_directory(entry)?;
    refuse_links(root, entry)?;
    if append {
        append_parts(path, parts)
    } else {
        rewrite_parts(path, entry, parts)
    }
}

/// Appends `parts` to the transcript at `path`, as it is.
fn append_parts(path: &Path, parts: &[PathBuf]) -> io::Result<Written> {
    let mut file = disk::append_nofollow(path)?;
    for part in parts {
        io::copy(&mut File::open(part)?, &mut file)?;
    }
    file.flush()?;
    Ok(Written {
        bytes: fs::metadata(path)?.len(),
        hash: disk::hash_file(path)?,
    })
}

/// Writes `parts` as the whole transcript at `path`, through a temporary
/// file in `entry` that is renamed into place.
fn rewrite_parts(path: &Path, entry: &Path, parts: &[PathBuf]) -> io::Result<Written> {
    let temporary = disk::temporary_in(entry);
    let made = copy_parts(parts, &temporary).and_then(|written| {
        fs::rename(&temporary, path)?;
        Ok(written)
    });
    if made.is_err() {
        // Nothing to do if it isn't there.
        let _ = fs::remove_file(&temporary);
    }
    made
}

/// Copies `parts`, in order, into a new file at `destination`.
fn copy_parts(parts: &[PathBuf], destination: &Path) -> io::Result<Written> {
    let mut sink = disk::Hashing::new(disk::create_private(destination)?);
    let mut bytes = 0;
    for part in parts {
        bytes += io::copy(&mut File::open(part)?, &mut sink)?;
    }
    sink.flush()?;
    Ok(Written {
        bytes,
        hash: sink.finish(),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use concierge_event::BlobHash;

    use super::{
        Held, Inspected, ToFill, ToSend, inspect, pieces, what_to_fill, what_to_send,
        write_transcript,
    };

    fn hash(text: &str) -> String {
        BlobHash::of(text.as_bytes()).to_string()
    }

    fn held(parts: &[&str], text: &str) -> Held {
        Held {
            session: "s".to_owned(),
            bytes: text.len() as u64,
            hash: hash(text),
            parts: parts.iter().map(|part| hash(part)).collect(),
        }
    }

    fn inspected(text: &str, prefix_matches: bool) -> Inspected {
        Inspected {
            length: text.len() as u64,
            complete: text.rfind('\n').map_or(0, |at| at as u64 + 1),
            prefix_matches,
            whole: BlobHash::of(text.as_bytes()),
        }
    }

    fn parts(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| hash(part)).collect()
    }

    #[test]
    fn a_transcript_that_grew_sends_only_what_was_appended_as_the_next_part() {
        let text = "one\ntwo\n";
        let now = "one\ntwo\nthree\n";

        assert_eq!(
            what_to_send(
                Some(&held(&["one\ntwo\n"], text)),
                "s",
                &parts(&["one\ntwo\n"]),
                &inspected(now, true)
            ),
            ToSend::Append {
                from: text.len() as u64,
                part: 1
            }
        );
    }

    #[test]
    fn a_transcript_that_didnt_grow_sends_nothing() {
        let text = "one\n";

        assert_eq!(
            what_to_send(
                Some(&held(&["one\n"], text)),
                "s",
                &parts(&["one\n"]),
                &inspected(text, true)
            ),
            ToSend::Nothing
        );
    }

    #[test]
    fn a_transcript_that_no_longer_starts_with_what_was_sent_goes_up_whole_as_part_0() {
        assert_eq!(
            what_to_send(
                Some(&held(&["one\n"], "one\n")),
                "s",
                &parts(&["one\n"]),
                &inspected("ONE\ntwo\n", false)
            ),
            ToSend::Whole
        );
    }

    #[test]
    fn a_log_with_parts_this_machine_doesnt_know_gets_the_new_bytes_as_a_part_it_has_already() {
        // Another Machine sent part 1 while this Machine's turn ran. This
        // Machine's bytes go as part 1 too, which the log's first loses to,
        // rather than as part 0, which would erase the other turn.
        assert_eq!(
            what_to_send(
                Some(&held(&["one\n"], "one\n")),
                "s",
                &parts(&["one\n", "from another machine\n"]),
                &inspected("one\ntwo\n", true)
            ),
            ToSend::Append { from: 4, part: 1 }
        );
    }

    #[test]
    fn a_log_that_doesnt_start_with_what_this_machine_sent_makes_the_whole_transcript_part_0() {
        assert_eq!(
            what_to_send(
                Some(&held(&["one\n"], "one\n")),
                "s",
                &parts(&["something else\n"]),
                &inspected("one\ntwo\n", true)
            ),
            ToSend::Whole
        );
    }

    #[test]
    fn a_transcript_never_sent_goes_up_whole() {
        assert_eq!(
            what_to_send(None, "s", &[], &inspected("one\n", false)),
            ToSend::Whole
        );
    }

    #[test]
    fn a_line_still_being_written_isnt_sent() {
        assert_eq!(
            what_to_send(None, "s", &[], &inspected("partial", false)),
            ToSend::Nothing
        );
    }

    #[test]
    fn the_log_is_put_down_whole_when_this_machine_has_no_file_or_a_different_one() {
        let log = parts(&["a\n", "b\n"]);
        let known = held(&["a\n", "b\n"], "a\nb\n");

        assert_eq!(
            what_to_fill(None, "s", &log, true, true, 4),
            ToFill::Rewrite
        );
        assert_eq!(
            what_to_fill(Some(&known), "s", &log, false, false, 0),
            ToFill::Rewrite
        );
        assert_eq!(
            what_to_fill(Some(&known), "s", &log, true, false, 4),
            ToFill::Rewrite
        );
    }

    #[test]
    fn a_file_that_holds_a_prefix_of_the_logs_parts_gets_the_rest_appended() {
        let known = held(&["a\n"], "a\n");

        assert_eq!(
            what_to_fill(
                Some(&known),
                "s",
                &parts(&["a\n", "b\n", "c\n"]),
                true,
                true,
                2
            ),
            ToFill::Append { from: 1 }
        );
    }

    #[test]
    fn a_file_with_bytes_the_log_hasnt_gets_the_log_written_over_it() {
        let known = held(&["a\n"], "a\n");

        assert_eq!(
            what_to_fill(Some(&known), "s", &parts(&["a\n", "b\n"]), true, true, 9),
            ToFill::Rewrite
        );
    }

    #[test]
    fn a_file_that_holds_what_the_log_has_is_left_alone() {
        let known = held(&["a\n", "b\n"], "a\nb\n");

        assert_eq!(
            what_to_fill(Some(&known), "s", &parts(&["a\n", "b\n"]), true, true, 4),
            ToFill::Nothing
        );
    }

    #[test]
    fn a_part_of_this_machines_that_the_log_dropped_is_written_back_from_the_log() {
        // Two Machines each appended a part 1: the log kept the other's.
        let known = held(&["a\n", "mine\n"], "a\nmine\n");

        assert_eq!(
            what_to_fill(
                Some(&known),
                "s",
                &parts(&["a\n", "theirs\n"]),
                true,
                true,
                7
            ),
            ToFill::Rewrite
        );
    }

    #[test]
    fn a_file_is_read_up_to_its_last_line_break_and_checked_against_what_was_sent() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("s.jsonl");
        fs::write(&path, "one\ntwo\nthr").unwrap();

        let read = inspect(&path, Some((4, &hash("one\n")))).unwrap().unwrap();

        assert_eq!((read.length, read.complete), (11, 8));
        assert!(read.prefix_matches);
        assert_eq!(read.whole, BlobHash::of(b"one\ntwo\n"));
        let other = inspect(&path, Some((4, &hash("ONE\n")))).unwrap().unwrap();
        assert!(!other.prefix_matches);
        assert!(
            inspect(&directory.path().join("missing"), None)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_transcript_is_appended_to_in_place_or_written_whole_through_a_rename() {
        let directory = tempfile::tempdir().unwrap();
        let entry = directory.path().join("entry");
        let path = entry.join("s.jsonl");
        let (first, second) = (directory.path().join("p1"), directory.path().join("p2"));
        fs::write(&first, "one\n").unwrap();
        fs::write(&second, "two\n").unwrap();

        let whole = write_transcript(
            &path,
            (&entry, &entry),
            &[first.clone(), second.clone()],
            false,
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\n");
        assert_eq!(whole.bytes, 8);
        assert_eq!(whole.hash, BlobHash::of(b"one\ntwo\n"));

        fs::write(&first, "three\n").unwrap();
        let appended = write_transcript(&path, (&entry, &entry), &[first], true).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "one\ntwo\nthree\n");
        assert_eq!(appended.hash, BlobHash::of(b"one\ntwo\nthree\n"));
        assert_eq!(
            fs::read_dir(&entry).unwrap().count(),
            1,
            "no temporary file is left in Claude Code's directory"
        );
    }

    #[test]
    fn a_range_that_fits_is_one_piece_and_a_larger_one_is_cut_at_line_breaks() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("s.jsonl");
        // Five lines of eight bytes.
        fs::write(&path, "{\"a\":1}\n".repeat(5)).unwrap();

        assert_eq!(pieces(&path, 0, 40, None).unwrap(), Some(vec![(0, 40)]));
        assert_eq!(pieces(&path, 0, 40, Some(40)).unwrap(), Some(vec![(0, 40)]));
        assert_eq!(
            pieces(&path, 0, 40, Some(20)).unwrap(),
            Some(vec![(0, 16), (16, 32), (32, 40)])
        );
        assert_eq!(
            pieces(&path, 8, 40, Some(16)).unwrap(),
            Some(vec![(8, 24), (24, 40)]),
            "from where an earlier part ended"
        );
    }

    #[test]
    fn a_line_longer_than_the_limit_has_no_piece_that_holds_it() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("s.jsonl");
        fs::write(&path, format!("short\n{}\nshort\n", "x".repeat(30))).unwrap();

        assert_eq!(pieces(&path, 0, 43, Some(16)).unwrap(), None);
    }

    #[test]
    fn a_transcript_in_an_entry_that_is_a_link_isnt_written() {
        let directory = tempfile::tempdir().unwrap();
        let outside = directory.path().join("outside");
        fs::create_dir(&outside).unwrap();
        let entry = directory.path().join("entry");
        std::os::unix::fs::symlink(&outside, &entry).unwrap();
        let part = directory.path().join("part");
        fs::write(&part, "one\n").unwrap();

        let refused = write_transcript(&entry.join("s.jsonl"), (&entry, &entry), &[part], false);

        assert!(refused.is_err());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
    }

    #[test]
    fn a_transcript_that_is_a_link_isnt_appended_to_or_read() {
        let directory = tempfile::tempdir().unwrap();
        let entry = directory.path().join("entry");
        fs::create_dir(&entry).unwrap();
        let target = directory.path().join("target");
        fs::write(&target, "precious\n").unwrap();
        let path = entry.join("s.jsonl");
        std::os::unix::fs::symlink(&target, &path).unwrap();
        let part = directory.path().join("part");
        fs::write(&part, "one\n").unwrap();

        let appended = write_transcript(&path, (&entry, &entry), &[part], true);

        assert!(appended.is_err());
        assert!(inspect(&path, None).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "precious\n");
    }
}
