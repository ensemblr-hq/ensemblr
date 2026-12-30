//! The shared memory in the daemon (ADR 0318): its rows, which every Harness
//! and Machine reads, its switch, and the facts a launch asks for.
//!
//! A row that can cross the Fleet never changes. An edit inserts a new one
//! and buries the old in the same transaction, and a deleted row keeps nothing
//! but its id, so a Fleet's exchange is a union in which a tombstone always
//! wins.

mod clean;
pub(crate) mod feed;
pub(crate) mod import;
pub(crate) mod prompt;
pub(crate) mod switch;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::memory::{
    DraftProblem, Memory, MemoryDraft, MemoryId, MemoryPlace, MemoryRow, SavedBy,
};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::Failure;
use rusqlite::{Connection, OptionalExtension as _, Row, params};
use sha2::{Digest as _, Sha256};

use crate::shared::Shared;
use crate::store::StoreError;

/// The ids one page of [`marks`] holds.
pub(crate) const MARKS_PAGE: usize = 5_000;

/// The text one batch of [`rows`] stops at.
pub(crate) const ROWS_MAX_BYTES: usize = 1 << 20;

/// The longest a Session's launch waits for the first import.
const FIRST_IMPORT_WAIT: Duration = Duration::from_secs(10);

/// The columns [`memory_of`] reads, in order.
const COLUMNS: &str = "id, scope, scope_id, name, kind, description, body, saved_by";

/// Which memories a save stands in for.
#[derive(Debug)]
pub(crate) enum Replaces {
    /// An agent's: every memory of the place under the saved name has to be
    /// among them.
    Agent(Vec<MemoryId>),
    /// The user's: the one they edit, with no check on the name.
    User(Option<MemoryId>),
}

impl Replaces {
    /// The memories the save buries.
    fn ids(&self) -> &[MemoryId] {
        match self {
            Self::Agent(ids) => ids,
            Self::User(id) => id.as_slice(),
        }
    }
}

/// Why a write was refused.
#[derive(Debug)]
pub(crate) enum Refused {
    /// The name is in use, by these.
    InUse(Vec<Memory>),
    /// No memory of that id lives in the place.
    NotHere(MemoryId),
    /// A field is over its limits.
    Invalid(DraftProblem),
    /// It holds a secret or a token.
    Secret,
    /// The store failed.
    Store(StoreError),
}

impl From<StoreError> for Refused {
    /// Wraps the store's `error`.
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// A memory an import found in a Harness's own files.
#[derive(Debug)]
pub(crate) struct Found {
    /// The folder and file it is in.
    pub(crate) source: String,
    /// SHA-256 of the file's bytes.
    pub(crate) hash: String,
    /// Where it belongs.
    pub(crate) place: MemoryPlace,
    /// Its content.
    pub(crate) draft: MemoryDraft,
}

/// Whether the user turned Shared memory on: what a launch and everything else
/// that acts on it asks. The list and the Fleet's exchange need the switch's
/// count too and read [`switch::current`]. The switch is a row in the store,
/// not a setting. Takes the daemon's `shared` state.
///
/// # Errors
///
/// [`Failure::Internal`] when the store can't be read: nothing guesses which
/// memory to use.
pub(crate) fn on(shared: &Shared) -> Result<bool, Failure> {
    switch::current(shared)
        .map(|switch| switch.on)
        .map_err(|error| crate::workspaces::internal(&error))
}

/// The repository `workspace`'s memories belong to: its clone's `origin`, or
/// its Project alone for a clone without one. What was filed under the Project
/// of a clone that now has an `origin` moves there first, and the Project is
/// published again, so a client finds its memories under the `origin` read here.
///
/// # Errors
///
/// Why the clone can't be read, so it is never taken for one without an
/// `origin`.
pub(crate) fn place_of(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
) -> Result<MemoryPlace, String> {
    let (project, path) = {
        let records = shared.state.records();
        let project = records
            .workspaces
            .get(&workspace)
            .map(|entry| entry.workspace.project)
            .ok_or("the Workspace is gone")?;
        let entry = records
            .projects
            .get(&project)
            .ok_or("its Project is gone")?;
        (project, entry.place.path.clone())
    };
    let origin = crate::projects::automation_origin_of(&path)?;
    crate::projects::republish(shared, project);
    let Some(origin) = origin else {
        return Ok(MemoryPlace::Project { project });
    };
    if let Err(error) = follow_origin(shared, project, &origin) {
        tracing::warn!(%error, "couldn't move the Project's memories to its repository");
    }
    Ok(MemoryPlace::Repository { origin })
}

/// Files what `project` kept while its clone had no `origin` under the
/// repository `origin`, in one transaction.
///
/// The rows keep their ids: a Project's rows never cross the Fleet, so no other
/// Machine holds one that could differ.
///
/// # Errors
///
/// The store's.
fn follow_origin(shared: &Arc<Shared>, project: ProjectId, origin: &str) -> Result<(), StoreError> {
    let moved = shared.state.store().local(|sql| {
        Ok(sql.execute(
            "UPDATE memories SET scope = 'repository', scope_id = ?1
             WHERE scope = 'project' AND scope_id = ?2",
            params![origin, project.to_string()],
        )?)
    })?;
    if moved > 0 {
        changed(shared);
    }
    Ok(())
}

/// Waits until a starting Session may read the memory: until the first
/// import ever has ended, and at most [`FIRST_IMPORT_WAIT`].
///
/// Takes the daemon's `shared` state. Returns at once while the memory is off,
/// on a daemon that imports nothing, and once an import is stored.
pub(crate) async fn settled(shared: &Shared) {
    if !shared.config.import_memories
        || !matches!(on(shared), Ok(true))
        || imported(shared).unwrap_or(true)
    {
        return;
    }
    let mut done = shared.memory_imported.subscribe();
    let _waited = tokio::time::timeout(FIRST_IMPORT_WAIT, done.wait_for(|done| *done)).await;
}

/// Saves `draft` in `place` as `by`, burying what it `replaces` in the same
/// transaction. The user may replace a memory of another place, which moves
/// it; with its content unchanged it keeps who saved it and when, and with
/// nothing changed nothing is written.
///
/// # Errors
///
/// [`Refused`] for a field over `by`'s limits, a secret, an id that is gone
/// or that an agent doesn't find in `place`, an agent's name in use, or a
/// store that fails. Nothing is written then.
pub(crate) fn save(
    shared: &Arc<Shared>,
    place: MemoryPlace,
    draft: MemoryDraft,
    replaces: &Replaces,
    by: SavedBy,
) -> Result<Memory, Refused> {
    let edited = match replaces {
        Replaces::User(Some(id)) => shared.state.store().read(|sql| find(sql, *id))?,
        _ => None,
    };
    if let Some(found) = edited.filter(|found| found.draft == draft) {
        if found.place == place {
            return Ok(found);
        }
        let moved = relocate(shared, &[found.id], &place)?;
        return moved.into_iter().next().ok_or(Refused::NotHere(found.id));
    }
    draft.check(&by).map_err(Refused::Invalid)?;
    if clean::redacted(shared, &draft).1 {
        return Err(Refused::Secret);
    }
    let memory = Memory {
        id: MemoryId::from_uuid(uuid::Uuid::now_v7()),
        place,
        draft,
        by,
    };
    shared.state.store().local(|sql| {
        if let Some(refused) = refusal(sql, &memory, replaces)? {
            return Ok(Err(refused));
        }
        insert(sql, &memory)?;
        for id in replaces.ids() {
            bury(sql, *id)?;
        }
        Ok(Ok(()))
    })??;
    changed(shared);
    Ok(memory)
}

/// Why saving `memory` in place of `replaces` is refused, if it is.
fn refusal(
    sql: &Connection,
    memory: &Memory,
    replaces: &Replaces,
) -> Result<Option<Refused>, StoreError> {
    for id in replaces.ids() {
        if find(sql, *id)?.is_none_or(|found| !may_replace(replaces, &found, &memory.place)) {
            return Ok(Some(Refused::NotHere(*id)));
        }
    }
    let Replaces::Agent(ids) = replaces else {
        return Ok(None);
    };
    let named = named(sql, &memory.place, &memory.draft.name)?;
    let unread = named.iter().any(|other| !ids.contains(&other.id));
    Ok(unread.then_some(Refused::InUse(named)))
}

/// Whether a save for `place` may bury `found`: any for the user, and for an
/// agent one that lives there, or an Unfiled one when it saves for its
/// repository, which files it.
fn may_replace(replaces: &Replaces, found: &Memory, place: &MemoryPlace) -> bool {
    matches!(replaces, Replaces::User(_))
        || found.place == *place
        || matches!(
            (replaces, &found.place, place),
            (
                Replaces::Agent(_),
                MemoryPlace::Unfiled { .. },
                MemoryPlace::Repository { .. } | MemoryPlace::Project { .. }
            )
        )
}

/// The live memories of the places `within`, or of every place for `None`:
/// newest first, imports last, ties by id.
///
/// # Errors
///
/// The store's.
pub(crate) fn read(
    shared: &Shared,
    within: Option<&[MemoryPlace]>,
) -> Result<Vec<Memory>, StoreError> {
    let all = shared.state.store().read(|sql| {
        let mut select = sql.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM memories WHERE scope IS NOT NULL ORDER BY saved_at DESC, id"
        ))?;
        let rows = select.query_map([], memory_of)?;
        Ok(rows
            .filter_map(Result::transpose)
            .collect::<Result<Vec<_>, _>>()?)
    })?;
    Ok(all
        .into_iter()
        .filter(|memory| within.is_none_or(|within| within.contains(&memory.place)))
        .collect())
}

/// Deletes the live memory `id`, which has to live in `place` when one is
/// named, and answers with its description.
///
/// # Errors
///
/// [`Refused::NotHere`] for an id that is gone or lives elsewhere, or the
/// store's.
pub(crate) fn delete(
    shared: &Arc<Shared>,
    id: MemoryId,
    place: Option<&MemoryPlace>,
) -> Result<String, Refused> {
    let deleted = shared.state.store().local(|sql| {
        let Some(found) =
            find(sql, id)?.filter(|found| place.is_none_or(|place| found.place == *place))
        else {
            return Ok(Err(Refused::NotHere(id)));
        };
        bury(sql, id)?;
        Ok(Ok(found.draft.description))
    })??;
    changed(shared);
    Ok(deleted)
}

/// Moves each of `ids` to `to`, as a new row that keeps who saved it, and
/// answers with the new rows. Ids already gone or already there are skipped.
///
/// # Errors
///
/// The store's.
pub(crate) fn relocate(
    shared: &Arc<Shared>,
    ids: &[MemoryId],
    to: &MemoryPlace,
) -> Result<Vec<Memory>, Refused> {
    let moved = shared.state.store().local(|sql| {
        let mut moved = Vec::new();
        for id in ids {
            let Some(memory) = find(sql, *id)?.filter(|memory| memory.place != *to) else {
                continue;
            };
            let new = Memory {
                id: MemoryId::from_uuid(uuid::Uuid::now_v7()),
                place: to.clone(),
                ..memory
            };
            insert(sql, &new)?;
            bury(sql, *id)?;
            moved.push(new);
        }
        Ok(moved)
    })?;
    if !moved.is_empty() {
        changed(shared);
    }
    Ok(moved)
}

/// Takes in what an import `found`, and notes each file as seen, so a memory
/// deleted, moved or edited since doesn't come back. Secrets are stored
/// redacted. Returns how many memories were new.
///
/// # Errors
///
/// The store's.
pub(crate) fn import(shared: &Arc<Shared>, found: Vec<Found>) -> Result<usize, StoreError> {
    let found: Vec<Found> = found
        .into_iter()
        .map(|one| Found {
            draft: clean::redacted(shared, &one.draft).0,
            ..one
        })
        .collect();
    let added = shared.state.store().local(|sql| {
        let mut added = 0;
        for one in found {
            added += usize::from(take_found(sql, one)?);
        }
        see(sql, "", "")?;
        Ok(added)
    })?;
    if added > 0 {
        tracing::info!(count = added, "imported memories");
        changed(shared);
    }
    Ok(added)
}

/// Whether an import has ever finished, an empty one included.
///
/// # Errors
///
/// The store's.
pub(crate) fn imported(shared: &Shared) -> Result<bool, StoreError> {
    shared.state.store().read(|sql| {
        Ok(sql.query_row(
            "SELECT EXISTS (SELECT 1 FROM memory_seen WHERE source = '')",
            [],
            |row| row.get(0),
        )?)
    })
}

/// Inserts `one` under its import id unless its file was seen before. Returns
/// whether the memory is new.
fn take_found(sql: &Connection, one: Found) -> Result<bool, StoreError> {
    if !see(sql, &one.source, &one.hash)? {
        return Ok(false);
    }
    if let Err(problem) = one.draft.check(&SavedBy::Imported) {
        tracing::warn!(
            scope = scope_of(&one.place).0,
            ?problem,
            "an imported memory is over its limits"
        );
        return Ok(false);
    }
    let memory = Memory {
        id: import_id(&one.place, &one.draft),
        place: one.place,
        draft: one.draft,
        by: SavedBy::Imported,
    };
    insert(sql, &memory)
}

/// Notes the file `source` with `hash` as seen. Returns whether it was new.
fn see(sql: &Connection, source: &str, hash: &str) -> Result<bool, StoreError> {
    let added = sql.execute(
        "INSERT OR IGNORE INTO memory_seen (source, hash) VALUES (?1, ?2)",
        params![source, hash],
    )?;
    Ok(added > 0)
}

/// The id an import of `draft` into `place` gets on every Machine: a v8 UUID
/// of the SHA-256 over the place and the content, each part preceded by its
/// length.
///
/// The spelling is wire format: two Machines that import one file have to
/// reach one row, and a tombstone has to keep it away.
fn import_id(place: &MemoryPlace, draft: &MemoryDraft) -> MemoryId {
    let (scope, scope_id) = scope_of(place);
    let mut hash = Sha256::new();
    for part in [
        scope,
        &scope_id,
        &draft.name,
        draft.kind.as_str(),
        &draft.description,
        &draft.text,
    ] {
        hash.update(u64::try_from(part.len()).unwrap_or(u64::MAX).to_le_bytes());
        hash.update(part);
    }
    let digest = hash.finalize();
    let mut bytes = [0; 16];
    for (byte, from) in bytes.iter_mut().zip(digest.iter()) {
        *byte = *from;
    }
    MemoryId::from_uuid(uuid::Builder::from_custom_bytes(bytes).into_uuid())
}

/// The ids after `after`, in id order, each with whether it lives, and
/// whether more follow. A Project's own memories are not among them.
///
/// # Errors
///
/// The store's.
pub(crate) fn marks(
    shared: &Shared,
    after: Option<MemoryId>,
) -> Result<(Vec<(MemoryId, bool)>, bool), StoreError> {
    let after = after.map(|id| id.to_string()).unwrap_or_default();
    let mut marks: Vec<(MemoryId, bool)> = shared.state.store().read(|sql| {
        let mut select = sql.prepare_cached(
            "SELECT id, scope IS NOT NULL FROM memories
             WHERE (scope IS NULL OR scope <> 'project') AND id > ?1
             ORDER BY id LIMIT ?2",
        )?;
        let limit = i64::try_from(MARKS_PAGE + 1).unwrap_or(i64::MAX);
        let rows = select.query_map(params![after, limit], |row| {
            Ok((row.get::<_, String>(0)?, row.get(1)?))
        })?;
        let rows = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, lives)| Some((id.parse().ok()?, lives)))
            .collect())
    })?;
    let more = marks.len() > MARKS_PAGE;
    marks.truncate(MARKS_PAGE);
    Ok((marks, more))
}

/// The rows of `ids`, in order, until their text passes 1 MiB. An unknown id
/// and a Project's own memory are left out.
///
/// # Errors
///
/// The store's.
pub(crate) fn rows(shared: &Shared, ids: &[MemoryId]) -> Result<Vec<MemoryRow>, StoreError> {
    shared.state.store().read(|sql| {
        let mut found = Vec::new();
        let mut bytes = 0;
        for id in ids {
            let memory = match find(sql, *id)? {
                Some(memory) if !memory.place.shared() => continue,
                Some(memory) => Some(memory),
                None if buried(sql, *id)? => None,
                None => continue,
            };
            bytes += memory
                .as_ref()
                .map_or(0, |memory| draft_bytes(&memory.draft));
            if bytes > ROWS_MAX_BYTES && !found.is_empty() {
                break;
            }
            found.push(MemoryRow { id: *id, memory });
        }
        Ok(found)
    })
}

/// The bytes of `draft` that count towards [`ROWS_MAX_BYTES`].
pub(crate) fn draft_bytes(draft: &MemoryDraft) -> usize {
    draft.name.len() + draft.description.len() + draft.text.len()
}

/// Takes in another Machine's `rows`: a tombstone overwrites or is inserted,
/// and a live row is inserted only where its id is unknown. A row over the
/// limits, or of a Project, is skipped. Returns whether anything changed.
///
/// # Errors
///
/// The store's.
pub(crate) fn take_in(shared: &Arc<Shared>, rows: Vec<MemoryRow>) -> Result<bool, StoreError> {
    let taken = shared.state.store().local(|sql| {
        let mut taken = 0_usize;
        for row in rows {
            let new = match row.memory {
                None => bury(sql, row.id)?,
                Some(memory) if acceptable(row.id, &memory) => insert(sql, &memory)?,
                Some(memory) => {
                    let scope = scope_of(&memory.place).0;
                    tracing::warn!(scope, "another Machine sent a memory that isn't taken in");
                    false
                }
            };
            taken += usize::from(new);
        }
        Ok(taken)
    })?;
    if taken > 0 {
        changed(shared);
    }
    Ok(taken > 0)
}

/// Whether the live row `id` another Machine sent may be stored.
fn acceptable(id: MemoryId, memory: &Memory) -> bool {
    memory.id == id && memory.place.shared() && memory.draft.check(&SavedBy::Imported).is_ok()
}

/// Announces a change, once it is committed: to the app's subscriptions and
/// to the Fleet's other members.
pub(crate) fn changed(shared: &Arc<Shared>) {
    feed::changed(shared);
    crate::fleet::tell_members(shared);
}

/// The `scope` and `scope_id` a row of `place` carries.
fn scope_of(place: &MemoryPlace) -> (&'static str, String) {
    match place {
        MemoryPlace::All => ("all", String::new()),
        MemoryPlace::Repository { origin } => ("repository", origin.clone()),
        MemoryPlace::Project { project } => ("project", project.to_string()),
        MemoryPlace::Unfiled { folder } => ("unfiled", folder.clone()),
    }
}

/// The place [`scope_of`] wrote; `None` for a scope this release doesn't
/// know.
fn place_from(scope: &str, id: String) -> Option<MemoryPlace> {
    match scope {
        "all" => Some(MemoryPlace::All),
        "repository" => Some(MemoryPlace::Repository { origin: id }),
        "project" => Some(MemoryPlace::Project {
            project: id.parse().ok()?,
        }),
        "unfiled" => Some(MemoryPlace::Unfiled { folder: id }),
        _ => None,
    }
}

/// A live `row` of [`COLUMNS`] as a memory; `None`, with a warning, for one
/// this release can't read, so it doesn't hide the others.
fn memory_of(row: &Row<'_>) -> rusqlite::Result<Option<Memory>> {
    let id: String = row.get(0)?;
    let scope: String = row.get(1)?;
    let kind: String = row.get(4)?;
    let by: String = row.get(7)?;
    let read = (
        id.parse().ok(),
        place_from(&scope, row.get(2)?),
        kind.parse().ok(),
        serde_json::from_str(&by).ok(),
    );
    let (Some(id), Some(place), Some(kind), Some(by)) = read else {
        tracing::warn!(%scope, "a stored memory can't be read");
        return Ok(None);
    };
    let draft = MemoryDraft {
        name: row.get(3)?,
        kind,
        description: row.get(5)?,
        text: row.get(6)?,
    };
    Ok(Some(Memory {
        id,
        place,
        draft,
        by,
    }))
}

/// The live memory `id`.
fn find(sql: &Connection, id: MemoryId) -> Result<Option<Memory>, StoreError> {
    let mut select = sql.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM memories WHERE id = ?1 AND scope IS NOT NULL"
    ))?;
    let found = select.query_row([id.to_string()], memory_of).optional()?;
    Ok(found.flatten())
}

/// Whether `id` is a tombstone.
fn buried(sql: &Connection, id: MemoryId) -> Result<bool, StoreError> {
    Ok(sql.query_row(
        "SELECT EXISTS (SELECT 1 FROM memories WHERE id = ?1 AND scope IS NULL)",
        [id.to_string()],
        |row| row.get(0),
    )?)
}

/// The live memories of `place` named `name`, newest first.
fn named(sql: &Connection, place: &MemoryPlace, name: &str) -> Result<Vec<Memory>, StoreError> {
    let (scope, scope_id) = scope_of(place);
    let mut select = sql.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM memories
         WHERE scope = ?1 AND scope_id = ?2 AND name = ?3 ORDER BY saved_at DESC, id"
    ))?;
    let rows = select.query_map(params![scope, scope_id, name], memory_of)?;
    Ok(rows
        .filter_map(Result::transpose)
        .collect::<Result<Vec<_>, _>>()?)
}

/// Inserts `memory` unless its id is taken, by a live row or a tombstone.
/// Returns whether it did.
fn insert(sql: &Connection, memory: &Memory) -> Result<bool, StoreError> {
    let (scope, scope_id) = scope_of(&memory.place);
    let by =
        serde_json::to_string(&memory.by).map_err(|error| StoreError::Encode(error.to_string()))?;
    let at = match &memory.by {
        SavedBy::Agent { at, .. } | SavedBy::User { at, .. } => Some(*at),
        SavedBy::Imported => None,
    };
    let added = sql.execute(
        "INSERT INTO memories
             (id, scope, scope_id, name, kind, description, body, saved_by, saved_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT (id) DO NOTHING",
        params![
            memory.id.to_string(),
            scope,
            scope_id,
            memory.draft.name,
            memory.draft.kind.as_str(),
            memory.draft.description,
            memory.draft.text,
            by,
            at
        ],
    )?;
    Ok(added > 0)
}

/// Makes `id` a tombstone, which keeps nothing else. Returns whether it
/// wasn't one already.
///
/// SQLite may keep a deleted text's bytes in free pages until it reuses them.
fn bury(sql: &Connection, id: MemoryId) -> Result<bool, StoreError> {
    let buried = sql.execute(
        "INSERT INTO memories (id) VALUES (?1)
         ON CONFLICT (id) DO UPDATE SET scope = NULL, scope_id = NULL, name = NULL,
             kind = NULL, description = NULL, body = NULL, saved_by = NULL, saved_at = NULL
         WHERE scope IS NOT NULL",
        [id.to_string()],
    )?;
    Ok(buried > 0)
}
