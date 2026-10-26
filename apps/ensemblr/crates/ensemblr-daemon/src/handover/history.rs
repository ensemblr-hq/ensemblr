//! A Workspace's Sessions on another Machine (plan §2.5.7, §9 Q4): each
//! Harness's transcript as append-only parts (`ensemblr_sync::files::parts`,
//! Concierge ADR 0074) at this Machine's place for that Harness, so the
//! next turn here resumes the same conversation, and the timeline as JSON
//! lines that other Machines read but never write.
//!
//! A transcript's place differs per Machine: Claude Code's entry is named
//! after the worktree's path, Codex finds a rollout by its thread wherever
//! its date directory is, and Pi opens a session by the name it was made
//! with. What this Machine holds of each is in `transcript_held`; the last
//! timeline entry it sent of each Session in `timeline_sent`.

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};

use ensemblr_core::session::HarnessId;
use ensemblr_core::sync::{SyncEvent, TimelinePart, TranscriptPart};
use ensemblr_core::timeline::{TimelineEntry, TimelineSeq};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_event::BlobRef;
use ensemblr_sync::files::disk;
use ensemblr_sync::files::parts::{
    self, Held, Staged, ToFill, ToSend, inspect, pieces, refuse_links, what_to_fill, what_to_send,
};
use rusqlite::{OptionalExtension as _, Transaction, params};

use super::chunks::CHUNK_MOST;
use super::{HandoverError, PREFIX, blocking, disk_failed, rows};
use crate::shared::Shared;
use crate::store::StoreError;
use crate::sync::port::SyncPort;

/// Where Codex and Pi keep their sessions, below their homes.
const SESSIONS: &str = "sessions";

/// Where each Harness keeps its files on this Machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Homes {
    /// The user's home, where `~/.claude/projects` is.
    pub(crate) home: PathBuf,
    /// Codex's home, `$CODEX_HOME` or `~/.codex`.
    pub(crate) codex: PathBuf,
    /// Pi's, `$PI_CODING_AGENT_DIR` or `~/.pi/agent`.
    pub(crate) pi: PathBuf,
}

impl Homes {
    /// This daemon's: from its own environment.
    ///
    /// shortcut: the daemon's environment, not the login shell's that the
    /// Harness probe reads; upgrade when `sessions` hands its backends'
    /// homes out.
    pub(crate) fn here() -> Self {
        let variable = |name: &str| {
            std::env::var_os(name)
                .filter(|value| Path::new(value).is_absolute())
                .map(PathBuf::from)
        };
        let home = variable("HOME").unwrap_or_else(|| PathBuf::from("/"));
        Self {
            codex: variable("CODEX_HOME").unwrap_or_else(|| home.join(".codex")),
            pi: variable("PI_CODING_AGENT_DIR").unwrap_or_else(|| home.join(".pi/agent")),
            home,
        }
    }
}

/// Where a Session's transcript is on this Machine, and the outermost
/// directory in which a link is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) path: PathBuf,
    pub(super) root: PathBuf,
}

/// Where `harness`'s transcript of its conversation `id` is for a turn in
/// `worktree`: `None` for the fake, which keeps none. Looks in Codex's and
/// Pi's directories, so it blocks.
pub(super) fn place(
    homes: &Homes,
    harness: HarnessId,
    id: ensemblr_base::SessionId,
    worktree: &Path,
) -> Option<Place> {
    match harness {
        HarnessId::ClaudeCode => {
            let entry = ensemblr_sandbox::claude_projects_entry(&homes.home, worktree);
            Some(Place {
                path: entry.join(format!("{id}.jsonl")),
                root: entry,
            })
        }
        HarnessId::Codex => {
            let sessions = ensemblr_codex::sessions_directory(&homes.codex);
            Some(Place {
                path: ensemblr_codex::rollout_path(&sessions, id),
                root: sessions,
            })
        }
        HarnessId::Pi => {
            let directory = ensemblr_pi::session_directory(&homes.pi, id);
            Some(Place {
                path: ensemblr_pi::find_session_file(&directory, id)
                    .unwrap_or_else(|| directory.join(ensemblr_pi::session_file_name(None, id))),
                root: homes.pi.join(SESSIONS),
            })
        }
        HarnessId::Fake => None,
    }
}

/// One Session, as the hand-over moves it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Moving<'a> {
    pub(super) workspace: WorkspaceId,
    pub(super) session: SessionId,
    pub(super) harness: HarnessId,
    /// The Harness's id for its conversation.
    pub(super) id: ensemblr_base::SessionId,
    pub(super) staging: &'a Path,
}

/// What this Machine holds of `moving`'s transcript.
fn held(shared: &Shared, moving: Moving<'_>) -> Result<Option<Held>, HandoverError> {
    shared
        .state
        .store()
        .read(|sql| {
            let row = sql
                .prepare_cached(
                    "SELECT bytes, hash, parts FROM transcript_held WHERE session = ?1",
                )?
                .query_row([moving.session.to_string()], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .optional()?;
            Ok(row.and_then(|(bytes, hash, parts)| {
                Some(Held {
                    // A Session's Harness id never changes once it is known.
                    session: moving.id.to_string(),
                    bytes: u64::try_from(bytes).ok()?,
                    hash,
                    parts: serde_json::from_str(&parts).ok()?,
                })
            }))
        })
        .map_err(|error| rows::store_failed(&error))
}

/// Remembers that this Machine holds `held` of `session`'s transcript.
fn put_held(sql: &Transaction<'_>, session: SessionId, held: &Held) -> Result<(), StoreError> {
    let parts = serde_json::to_string(&held.parts)
        .map_err(|error| StoreError::Encode(error.to_string()))?;
    sql.execute(
        "INSERT OR REPLACE INTO transcript_held (session, bytes, hash, parts) VALUES (?1, ?2, ?3, ?4)",
        params![
            session.to_string(),
            i64::try_from(held.bytes).unwrap_or(i64::MAX),
            held.hash,
            parts
        ],
    )?;
    Ok(())
}

/// The largest file a part may be for `port`.
fn limit(port: &impl SyncPort) -> u64 {
    match port.max_file() {
        0 => CHUNK_MOST,
        most => most.min(CHUNK_MOST),
    }
}

/// Sends what was appended to `moving`'s transcript at `place`, or all of
/// it when it doesn't continue `logged`, the log's parts, as parts cut at
/// line breaks to fit, and records them.
pub(super) async fn send_transcript(
    shared: &Shared,
    port: &impl SyncPort,
    (moving, place): (Moving<'_>, &Place),
    logged: &[TranscriptPart],
) -> Result<(), HandoverError> {
    if moving.harness != HarnessId::ClaudeCode {
        let (root, entry) = (place.root.clone(), parent(&place.path, &place.root));
        blocking(move || refuse_links(&root, &entry))
            .await?
            .map_err(|error| disk_failed(&error, &place.path))?;
    }
    let held = held(shared, moving)?;
    let log: Vec<String> = logged
        .iter()
        .map(|part| part.blob.hash.to_string())
        .collect();
    let Some(inspected) = read(place, held.as_ref()).await? else {
        return Ok(());
    };
    let (from, first) = match what_to_send(held.as_ref(), &moving.id.to_string(), &log, &inspected)
    {
        ToSend::Nothing => return Ok(()),
        ToSend::Append { from, part } => (from, part),
        ToSend::Whole => (0, 0),
    };
    let (target, most) = (place.path.clone(), limit(port));
    let ranges = blocking(move || pieces(&target, from, inspected.complete, Some(most)))
        .await?
        .map_err(|error| disk_failed(&error, &place.path))?;
    let Some(ranges) = ranges else {
        tracing::warn!(session = %moving.session, "a line of the transcript is too large to move, so it stays here");
        return Ok(());
    };
    let mut staged = Staged::default();
    let copies = copy_pieces((moving, place), &ranges, &mut staged).await?;
    let paths: Vec<&Path> = copies.iter().map(PathBuf::as_path).collect();
    let blobs = port.upload(&paths).await?;
    let mut parts = match (&held, first) {
        (Some(held), 1..) => held.parts.clone(),
        _ => Vec::new(),
    };
    parts.extend(blobs.iter().map(|blob| blob.hash.to_string()));
    let now = Held {
        session: moving.id.to_string(),
        bytes: inspected.complete,
        hash: inspected.whole.to_string(),
        parts,
    };
    let ends = ranges.iter().map(|(_, end)| *end);
    record_parts(
        shared,
        moving,
        (first, blobs.into_iter().zip(ends).collect()),
        &now,
    )
}

/// Records `sent`, each part's blob and where it ends, numbered from
/// `first`, and `now` as what this Machine holds with the last.
fn record_parts(
    shared: &Shared,
    moving: Moving<'_>,
    (first, sent): (u32, Vec<(BlobRef, u64)>),
    now: &Held,
) -> Result<(), HandoverError> {
    let count = sent.len();
    for (index, ((blob, end), part)) in sent.into_iter().zip(first..).enumerate() {
        let event = SyncEvent::TranscriptStored {
            session: moving.session,
            part,
            blob,
            bytes: end,
        };
        rows::record(shared, moving.workspace, event, |sql| {
            if index + 1 == count {
                put_held(sql, moving.session, now)
            } else {
                Ok(())
            }
        })?;
    }
    Ok(())
}

/// What the transcript at `place` holds now, against `held`: `None` when
/// there is none.
async fn read(
    place: &Place,
    held: Option<&Held>,
) -> Result<Option<parts::Inspected>, HandoverError> {
    let asked = held.map(|held| (held.bytes, held.hash.clone()));
    let target = place.path.clone();
    blocking(move || {
        inspect(
            &target,
            asked.as_ref().map(|(bytes, hash)| (*bytes, hash.as_str())),
        )
    })
    .await?
    .map_err(|error| disk_failed(&error, &place.path))
}

/// Copies each of `ranges` of the transcript at `place` into a file of its
/// own in the staging directory, removed with `staged`.
async fn copy_pieces(
    (moving, place): (Moving<'_>, &Place),
    ranges: &[(u64, u64)],
    staged: &mut Staged,
) -> Result<Vec<PathBuf>, HandoverError> {
    let mut copies = Vec::new();
    for (start, end) in ranges.iter().copied() {
        let copy = staged.add(disk::temporary_in(moving.staging, PREFIX));
        let (source, to) = (place.path.clone(), copy.clone());
        blocking(move || disk::copy_range(&source, start, end, &to))
            .await?
            .map_err(|error| disk_failed(&error, &place.path))?;
        copies.push(copy);
    }
    Ok(copies)
}

/// The directory of `path`, or `root` when it has none.
fn parent(path: &Path, root: &Path) -> PathBuf {
    path.parent()
        .map_or_else(|| root.to_owned(), Path::to_owned)
}

/// Puts `logged`, the log's parts of `moving`'s transcript, at `place`
/// when the file there isn't them: the rest appended to a file that holds
/// their start, else the whole written over it. A Pi session this Machine
/// lacks gets the name its first part's header gives it.
pub(super) async fn bring_down_transcript(
    shared: &Shared,
    port: &impl SyncPort,
    (moving, place): (Moving<'_>, &Place),
    logged: &[TranscriptPart],
) -> Result<(), HandoverError> {
    if logged.is_empty() {
        return Ok(());
    }
    let log: Vec<String> = logged
        .iter()
        .map(|part| part.blob.hash.to_string())
        .collect();
    let held = held(shared, moving)?;
    let inspected = read(place, held.as_ref()).await?;
    let fill = what_to_fill(
        held.as_ref(),
        &moving.id.to_string(),
        &log,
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
    let mut downloads = Vec::new();
    for part in logged.iter().skip(first) {
        let to = staged.add(disk::temporary_in(moving.staging, PREFIX));
        port.download(&part.blob, &to).await?;
        downloads.push(to);
    }
    let entry = parent(&place.path, &place.root);
    let path = if inspected.is_none() && moving.harness == HarnessId::Pi {
        let (first, id) = (downloads.first().cloned(), moving.id);
        let name = blocking(move || ensemblr_pi::session_file_name(first.as_deref(), id)).await?;
        entry.join(name)
    } else {
        place.path.clone()
    };
    let (target, root, at) = (path.clone(), place.root.clone(), entry.clone());
    let append = matches!(fill, ToFill::Append { .. });
    let written = blocking(move || parts::write(&target, (&root, &at), &downloads, append, PREFIX))
        .await?
        .map_err(|error| disk_failed(&error, &path))?;
    let now = Held {
        session: moving.id.to_string(),
        bytes: written.bytes,
        hash: written.hash.to_string(),
        parts: log,
    };
    shared
        .state
        .store()
        .local(|sql| put_held(sql, moving.session, &now))
        .map_err(|error| rows::store_failed(&error))
}

/// The last timeline entry of `session` this Machine sent or took in.
fn sent_through(shared: &Shared, session: SessionId) -> Result<u64, HandoverError> {
    shared
        .state
        .store()
        .read(|sql| {
            let through: Option<i64> = sql
                .prepare_cached("SELECT through FROM timeline_sent WHERE session = ?1")?
                .query_row([session.to_string()], |row| row.get(0))
                .optional()?;
            Ok(through
                .and_then(|through| u64::try_from(through).ok())
                .unwrap_or(0))
        })
        .map_err(|error| rows::store_failed(&error))
}

/// Remembers `through` as `session`'s last entry sent or taken in, unless
/// a later one is.
fn put_sent(sql: &Transaction<'_>, session: SessionId, through: u64) -> Result<(), StoreError> {
    sql.execute(
        "INSERT INTO timeline_sent (session, through) VALUES (?1, ?2) \
         ON CONFLICT (session) DO UPDATE SET through = max(through, excluded.through)",
        params![
            session.to_string(),
            i64::try_from(through).unwrap_or(i64::MAX)
        ],
    )?;
    Ok(())
}

/// Sends `moving`'s timeline entries after the last sent, as JSON lines,
/// in ranges that fit the server's file limit: one `TimelineStored` each.
pub(super) async fn send_timeline(
    shared: &Shared,
    port: &impl SyncPort,
    moving: Moving<'_>,
) -> Result<(), HandoverError> {
    let through = sent_through(shared, moving.session)?;
    let entries: Vec<(u64, String)> = shared
        .state
        .store()
        .read(|sql| {
            let mut statement = sql.prepare_cached(
                "SELECT seq, body FROM timeline WHERE session = ?1 AND seq > ?2 ORDER BY seq",
            )?;
            let rows = statement.query_map(
                params![
                    moving.session.to_string(),
                    i64::try_from(through).unwrap_or(i64::MAX)
                ],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
            )?;
            let mut entries = Vec::new();
            for row in rows {
                let (seq, body) = row?;
                entries.extend(u64::try_from(seq).ok().map(|seq| (seq, body)));
            }
            Ok(entries)
        })
        .map_err(|error| rows::store_failed(&error))?;
    let most = usize::try_from(limit(port)).unwrap_or(usize::MAX);
    let mut ranges: Vec<&[(u64, String)]> = Vec::new();
    let mut start = 0;
    let mut bytes = 0;
    for (index, (_, body)) in entries.iter().enumerate() {
        if index > start && bytes + body.len() + 1 > most {
            ranges.extend(entries.get(start..index));
            (start, bytes) = (index, 0);
        }
        bytes += body.len() + 1;
    }
    ranges.extend(entries.get(start..).filter(|rest| !rest.is_empty()));
    for range in ranges {
        let (Some((from, _)), Some((last, _))) = (range.first(), range.last()) else {
            continue;
        };
        let mut staged = Staged::default();
        let file = staged.add(disk::temporary_in(moving.staging, PREFIX));
        let (lines, written) = (range.to_vec(), file.clone());
        blocking(move || write_lines(&written, &lines))
            .await?
            .map_err(|error| disk_failed(&error, &file))?;
        let blob: BlobRef = port
            .upload(&[file.as_path()])
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| HandoverError::Failed("the engine named no blob".to_owned()))?;
        let event = SyncEvent::TimelineStored {
            session: moving.session,
            from: TimelineSeq(*from),
            through: TimelineSeq(*last),
            blob,
        };
        let last = *last;
        rows::record(shared, moving.workspace, event, |sql| {
            put_sent(sql, moving.session, last)
        })?;
    }
    Ok(())
}

/// Writes each body of `lines` as a line of a new file at `path`.
fn write_lines(path: &Path, lines: &[(u64, String)]) -> io::Result<()> {
    let mut out = io::BufWriter::new(disk::create_private(path)?);
    for (_, body) in lines {
        out.write_all(body.as_bytes())?;
        out.write_all(b"\n")?;
    }
    out.flush()
}

/// Takes `moving`'s timeline ranges in `logged` that go past what this
/// Machine has into its timeline, read only: an entry it has already is
/// left as it is.
pub(super) async fn bring_down_timeline(
    shared: &Shared,
    port: &impl SyncPort,
    moving: Moving<'_>,
    logged: &[TimelinePart],
) -> Result<(), HandoverError> {
    let held = shared
        .state
        .store()
        .read(|sql| {
            let last: Option<i64> = sql
                .prepare_cached("SELECT max(seq) FROM timeline WHERE session = ?1")?
                .query_row([moving.session.to_string()], |row| row.get(0))?;
            Ok(last.and_then(|last| u64::try_from(last).ok()).unwrap_or(0))
        })
        .map_err(|error| rows::store_failed(&error))?;
    for range in logged.iter().filter(|range| range.through.0 > held) {
        let mut staged = Staged::default();
        let file = staged.add(disk::temporary_in(moving.staging, PREFIX));
        port.download(&range.blob, &file).await?;
        let read = file.clone();
        let entries = blocking(move || read_lines(&read))
            .await?
            .map_err(|error| disk_failed(&error, &file))?;
        let through = range.through.0;
        shared
            .state
            .store()
            .local(|sql| {
                let mut insert = sql.prepare_cached(
                    "INSERT OR IGNORE INTO timeline (session, seq, turn, kind, parent_call, body, at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )?;
                for (entry, body) in &entries {
                    insert.execute(params![
                        moving.session.to_string(),
                        i64::try_from(entry.seq.0).unwrap_or(i64::MAX),
                        entry.turn,
                        entry.kind.code(),
                        entry.parent_call,
                        body,
                        entry.at
                    ])?;
                }
                put_sent(sql, moving.session, through)
            })
            .map_err(|error| rows::store_failed(&error))?;
    }
    Ok(())
}

/// The entries of the JSON lines at `path`, each with its line; a line
/// that isn't an entry is left out.
fn read_lines(path: &Path) -> io::Result<Vec<(TimelineEntry, String)>> {
    let mut entries = Vec::new();
    for line in BufReader::new(disk::open_nofollow(path)?).lines() {
        let line = line?;
        match serde_json::from_str::<TimelineEntry>(&line) {
            Ok(entry) => entries.push((entry, line)),
            Err(error) => tracing::warn!(%error, "skipping a timeline line that isn't an entry"),
        }
    }
    Ok(entries)
}
