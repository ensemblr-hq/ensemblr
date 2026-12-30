//! What the events of the `files` group say a Task's Scratch, a Task's
//! transcript and a Project's Instructions and Memory hold (ADR 0074, 0075).
//!
//! The files themselves are blobs on the Sync server. These tables keep
//! which blob is which file, folded in log order so every Machine agrees:
//! the latest event for a file wins, and a transcript's parts follow one
//! rule that doesn't depend on who wrote them.

use std::path::PathBuf;

use concierge_core::{MachineId, ProjectId, SessionId, TaskId};
use concierge_event::codec::StoredEvent;
use concierge_event::{
    BlobHash, BlobRef, BlobSeal, Event, FileContent, FilesEvent, Hlc, ProjectFile, ProjectFileRoot,
    ScratchFile,
};
use rusqlite::{Connection, OptionalExtension as _, Row, Transaction, params};
use uuid::Uuid;

use crate::error::StoreError;
use crate::projection::{hlc, key, readable};
use crate::query::collect;
use crate::scope::Scope;

/// A file of a Task's Scratch as the log last described it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScratchEntry {
    /// Where the file is, relative to the Scratch.
    pub path: PathBuf,
    /// What it holds. A file the log says was removed stays here as
    /// [`FileContent::Removed`], so a file that was never mentioned isn't
    /// mistaken for one that was.
    pub content: FileContent,
    /// The Machine that recorded it.
    pub machine: MachineId,
    /// When it was recorded.
    pub at: Hlc,
}

/// A Task's Claude Code transcript as the log puts it together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionParts {
    /// The Claude Code session the transcript belongs to.
    pub session: SessionId,
    /// The transcript's parts, in order, from the part that started it.
    pub parts: Vec<BlobRef>,
}

/// A file of a Project's Instructions or Memory as the log last described
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFileEntry {
    /// Which file.
    pub file: ProjectFile,
    /// What it holds.
    pub content: FileContent,
    /// The version it was made from, which a 3-way merge starts from.
    pub base: Option<BlobHash>,
    /// The Machine that recorded it.
    pub machine: MachineId,
    /// When it was recorded.
    pub at: Hlc,
}

/// Folds `event`, if it is an event of the `files` group this version can
/// read, recorded by `machine` at `at`. One it can't read changes nothing
/// (ADR 0011).
pub(crate) fn apply(
    transaction: &Transaction<'_>,
    at: Hlc,
    machine: Uuid,
    event: &StoredEvent,
) -> Result<(), StoreError> {
    let Ok(Some(Event::Files(event))) = event.to_event() else {
        return Ok(());
    };
    match event {
        FilesEvent::ScratchStored { task, files } => {
            for file in &files {
                store_scratch_file(transaction, task, file, at, machine)?;
            }
            Ok(())
        }
        FilesEvent::SessionStored {
            task,
            session,
            part,
            blob,
        } => store_session_part(transaction, task, session, part, blob),
        FilesEvent::ProjectFileStored {
            project,
            file,
            content,
            base,
        } => store_project_file(transaction, project, &file, content, base, at, machine),
        _ => Ok(()),
    }
}

/// The columns a file's content is kept in: its state, its hash and size
/// where it has them, and the name and key of its blob where it has one.
struct Columns {
    state: &'static str,
    hash: Option<[u8; 32]>,
    size: Option<i64>,
    name: Option<[u8; 32]>,
    key: Option<[u8; 32]>,
}

/// The columns `content` fills.
fn content_columns(content: FileContent) -> Columns {
    let (state, size, blob) = match content {
        FileContent::Stored(blob) => ("stored", Some(blob.size), Some(blob)),
        FileContent::TooLarge { size } => ("too_large", Some(size), None),
        FileContent::Removed => ("removed", None, None),
    };
    let seal = blob.and_then(|blob| blob.seal);
    Columns {
        state,
        hash: blob.map(|blob| *blob.hash.as_bytes()),
        size: size.map(to_sql),
        name: seal.map(|seal| *seal.name.as_bytes()),
        key: seal.map(|seal| seal.key),
    }
}

/// The seal the columns `name` and `key` of `row` say, starting at column
/// `first`: `None` unless both are there.
fn seal_of(row: &Row<'_>, first: usize) -> Result<Option<BlobSeal>, StoreError> {
    let name: Option<Vec<u8>> = row.get(first)?;
    let key: Option<Vec<u8>> = row.get(first + 1)?;
    let (Some(name), Some(key)) = (name, key) else {
        return Ok(None);
    };
    Ok(Some(BlobSeal {
        name: blob_hash(name)?,
        key: <[u8; 32]>::try_from(key).map_err(|key| StoreError::Corrupt {
            reason: format!("a blob key of {} bytes", key.len()),
        })?,
    }))
}

/// A size as SQLite stores it. A file can't be larger than `i64::MAX`
/// bytes, so a larger number is clamped.
pub(crate) fn to_sql(size: u64) -> i64 {
    i64::try_from(size).unwrap_or(i64::MAX)
}

pub(crate) fn from_sql(size: i64) -> Result<u64, StoreError> {
    u64::try_from(size).map_err(|_| StoreError::Corrupt {
        reason: format!("negative size {size}"),
    })
}

pub(crate) fn blob_hash(bytes: Vec<u8>) -> Result<BlobHash, StoreError> {
    <[u8; 32]>::try_from(bytes)
        .map(BlobHash::from_bytes)
        .map_err(|bytes| StoreError::Corrupt {
            reason: format!("a blob hash of {} bytes", bytes.len()),
        })
}

/// The content the columns `state`, `hash`, `size`, `name` and `key` of
/// `row` say, starting at column `first`.
fn content_of(row: &Row<'_>, first: usize) -> Result<FileContent, StoreError> {
    let state: String = row.get(first)?;
    let hash: Option<Vec<u8>> = row.get(first + 1)?;
    let size: Option<i64> = row.get(first + 2)?;
    match (state.as_str(), hash, size) {
        ("stored", Some(hash), Some(size)) => Ok(FileContent::Stored(BlobRef {
            hash: blob_hash(hash)?,
            size: from_sql(size)?,
            seal: seal_of(row, first + 3)?,
        })),
        ("too_large", _, Some(size)) => Ok(FileContent::TooLarge {
            size: from_sql(size)?,
        }),
        ("removed", _, _) => Ok(FileContent::Removed),
        (state, ..) => Err(StoreError::Corrupt {
            reason: format!("a file's state {state:?} with no content to go with it"),
        }),
    }
}

fn store_scratch_file(
    transaction: &Transaction<'_>,
    task: TaskId,
    file: &ScratchFile,
    at: Hlc,
    machine: Uuid,
) -> Result<(), StoreError> {
    let Some(path) = file.path.to_str() else {
        return Ok(());
    };
    let columns = content_columns(file.content);
    transaction
        .prepare_cached(
            "INSERT OR REPLACE INTO scratch_files
             (task, path, state, hash, size, name, key, machine, hlc)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?
        .execute(params![
            key(task.uuid()),
            path,
            columns.state,
            columns.hash,
            columns.size,
            columns.name,
            columns.key,
            key(machine),
            at.to_packed()
        ])?;
    Ok(())
}

/// Part 0 starts the transcript over. A later part counts only when it is
/// the next one the transcript is missing and belongs to the session the
/// transcript has: two Machines that each appended a part with the same
/// number keep only the first in the log (ADR 0074).
fn store_session_part(
    transaction: &Transaction<'_>,
    task: TaskId,
    session: SessionId,
    part: u32,
    blob: BlobRef,
) -> Result<(), StoreError> {
    let task = key(task.uuid());
    let session = key(session.uuid());
    if part == 0 {
        transaction
            .prepare_cached("DELETE FROM session_parts WHERE task = ?1")?
            .execute(params![task])?;
    } else {
        let last: Option<(i64, Vec<u8>)> = transaction
            .prepare_cached(
                "SELECT part, session FROM session_parts WHERE task = ?1
                 ORDER BY part DESC LIMIT 1",
            )?
            .query_row(params![task], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        if last != Some((i64::from(part) - 1, session.to_vec())) {
            return Ok(());
        }
    }
    transaction
        .prepare_cached(
            "INSERT INTO session_parts (task, part, session, hash, size, name, key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute(params![
            task,
            part,
            session,
            blob.hash.as_bytes(),
            to_sql(blob.size),
            blob.seal.map(|seal| *seal.name.as_bytes()),
            blob.seal.map(|seal| seal.key)
        ])?;
    Ok(())
}

fn root_word(root: ProjectFileRoot) -> &'static str {
    match root {
        ProjectFileRoot::Directory => "directory",
        ProjectFileRoot::Memory => "memory",
    }
}

fn root_of(word: &str) -> Result<ProjectFileRoot, StoreError> {
    match word {
        "directory" => Ok(ProjectFileRoot::Directory),
        "memory" => Ok(ProjectFileRoot::Memory),
        other => Err(StoreError::Corrupt {
            reason: format!("a Project file root {other:?}"),
        }),
    }
}

fn store_project_file(
    transaction: &Transaction<'_>,
    project: ProjectId,
    file: &ProjectFile,
    content: FileContent,
    base: Option<BlobHash>,
    at: Hlc,
    machine: Uuid,
) -> Result<(), StoreError> {
    let Some(path) = file.path.to_str() else {
        return Ok(());
    };
    let columns = content_columns(content);
    transaction
        .prepare_cached(
            "INSERT OR REPLACE INTO project_files
             (project, root, path, state, hash, size, name, key, base, machine, hlc)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )?
        .execute(params![
            key(project.uuid()),
            root_word(file.root),
            path,
            columns.state,
            columns.hash,
            columns.size,
            columns.name,
            columns.key,
            base.as_ref().map(BlobHash::as_bytes),
            key(machine),
            at.to_packed()
        ])?;
    if let (Some(hash), Some(size), Some(name), Some(blob_key)) =
        (columns.hash, columns.size, columns.name, columns.key)
    {
        transaction
            .prepare_cached(
                "INSERT OR IGNORE INTO project_blobs (project, hash, size, name, key)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute(params![key(project.uuid()), hash, size, name, blob_key])?;
    }
    Ok(())
}

pub(crate) fn scratch_files(
    connection: &Connection,
    task: TaskId,
) -> Result<Vec<ScratchEntry>, StoreError> {
    collect(
        connection,
        "SELECT path, state, hash, size, name, key, machine, hlc FROM scratch_files
         WHERE task = ?1 ORDER BY path",
        params![key(task.uuid())],
        |row| {
            Ok(ScratchEntry {
                path: PathBuf::from(row.get::<_, String>(0)?),
                content: content_of(row, 1)?,
                machine: MachineId::from_uuid(Uuid::from_bytes(row.get(6)?)),
                at: hlc(row.get(7)?)?,
            })
        },
    )
}

pub(crate) fn session_parts(
    connection: &Connection,
    task: TaskId,
) -> Result<Option<SessionParts>, StoreError> {
    let parts = collect(
        connection,
        "SELECT session, hash, size, name, key FROM session_parts
         WHERE task = ?1 ORDER BY part",
        params![key(task.uuid())],
        |row| {
            Ok((
                SessionId::from_uuid(Uuid::from_bytes(row.get(0)?)),
                BlobRef {
                    hash: blob_hash(row.get(1)?)?,
                    size: from_sql(row.get(2)?)?,
                    seal: seal_of(row, 3)?,
                },
            ))
        },
    )?;
    Ok(parts.first().map(|(session, _)| SessionParts {
        session: *session,
        parts: parts.iter().map(|(_, blob)| *blob).collect(),
    }))
}

pub(crate) fn project_files(
    connection: &Connection,
    project: ProjectId,
) -> Result<Vec<ProjectFileEntry>, StoreError> {
    collect(
        connection,
        "SELECT root, path, state, hash, size, name, key, base, machine, hlc FROM project_files
         WHERE project = ?1 ORDER BY root, path",
        params![key(project.uuid())],
        |row| {
            Ok(ProjectFileEntry {
                file: ProjectFile {
                    root: root_of(&row.get::<_, String>(0)?)?,
                    path: PathBuf::from(row.get::<_, String>(1)?),
                },
                content: content_of(row, 2)?,
                base: row
                    .get::<_, Option<Vec<u8>>>(7)?
                    .map(blob_hash)
                    .transpose()?,
                machine: MachineId::from_uuid(Uuid::from_bytes(row.get(8)?)),
                at: hlc(row.get(9)?)?,
            })
        },
    )
}

/// Every version of `file`, one of `project`'s, that the log has, the newest
/// first. An event this version can't read is left out.
///
/// # Errors
///
/// [`StoreError::Database`] or [`StoreError::Corrupt`].
pub(crate) fn project_file_versions(
    connection: &Connection,
    project: ProjectId,
    file: &ProjectFile,
) -> Result<Vec<ProjectFileEntry>, StoreError> {
    let (kind, scope) = Scope::Project(project.uuid()).indexed();
    let versions = collect(
        connection,
        "SELECT events.payload, events.machine, events.hlc
         FROM event_scopes JOIN events USING (position)
         WHERE event_scopes.kind = ?1 AND event_scopes.scope = ?2
         ORDER BY event_scopes.hlc DESC, event_scopes.machine DESC, event_scopes.sequence DESC",
        params![kind, key(scope)],
        |row| {
            let Some((
                _,
                Event::Files(FilesEvent::ProjectFileStored {
                    file: stored,
                    content,
                    base,
                    ..
                }),
            )) = readable(&row.get::<_, String>(0)?)
            else {
                return Ok(None);
            };
            Ok(Some(ProjectFileEntry {
                file: stored,
                content,
                base,
                machine: MachineId::from_uuid(Uuid::from_bytes(row.get(1)?)),
                at: hlc(row.get(2)?)?,
            }))
        },
    )?;
    Ok(versions
        .into_iter()
        .flatten()
        .filter(|version| version.file == *file)
        .collect())
}

/// The encrypted blob of a version of `project`'s files that held `hash`,
/// which any event of the Project stored.
pub(crate) fn project_blob(
    connection: &Connection,
    project: ProjectId,
    hash: &BlobHash,
) -> Result<Option<BlobRef>, StoreError> {
    connection
        .prepare_cached(
            "SELECT size, name, key FROM project_blobs WHERE project = ?1 AND hash = ?2",
        )?
        .query_row(params![key(project.uuid()), hash.as_bytes()], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, Vec<u8>>(1)?,
                row.get::<_, Vec<u8>>(2)?,
            ))
        })
        .optional()?
        .map(|(size, name, blob_key)| {
            Ok(BlobRef {
                hash: *hash,
                size: from_sql(size)?,
                seal: Some(BlobSeal {
                    name: blob_hash(name)?,
                    key: <[u8; 32]>::try_from(blob_key).map_err(|blob_key| {
                        StoreError::Corrupt {
                            reason: format!("a blob key of {} bytes", blob_key.len()),
                        }
                    })?,
                }),
            })
        })
        .transpose()
}
