//! What the hand-over reads of the log, and the local rows it keeps.
//!
//! A Workspace another Machine made has no record here until it moves
//! here, so its record and its [`WorkspaceSync`] are folded from its
//! Subject's events, by the log's per-Subject index, whenever a part is
//! written or applied: whoever took them in, this Machine's records never
//! have to.
//!
//! `workspace_sync` keeps, per Workspace, the digest of what this Machine
//! held when it last wrote or applied a part, and that part: an unchanged
//! digest writes no part, and a changed one before an apply is this
//! Machine's own work, kept first as an Orphaned ref.

use ensemblr_core::events::{self, ProjectEvent, WorkspaceEvent, fold_project, fold_workspace};
use ensemblr_core::sync::{self as core_sync, SyncEvent, WorkspaceSync};
use ensemblr_core::{Project, ProjectId, Workspace, WorkspaceId};
use ensemblr_event::{Recorded, Subject};
use ensemblr_log::{Subjects, Table};
use rusqlite::{OptionalExtension as _, Transaction, params};

use super::HandoverError;
use crate::shared::Shared;
use crate::store::StoreError;

/// How many of a Subject's events one read takes.
const PAGE: usize = 512;

/// A Workspace as its Subject's events say.
#[derive(Debug, Default)]
pub(super) struct Folded {
    /// Its record, unless it was never created or was deleted.
    pub(super) workspace: Option<Workspace>,
    /// Its sync.
    pub(super) sync: WorkspaceSync,
}

/// What this Machine keeps about one Workspace's sync.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Row {
    /// Whether this Machine holds its lease (the lease's column).
    pub(super) lease_held: bool,
    /// The event of the part it last applied or wrote.
    pub(super) applied: Option<String>,
    /// The digest of what it held then.
    pub(super) digest: Option<Vec<u8>>,
}

/// Logs `error` and answers [`HandoverError::Failed`].
pub(super) fn store_failed(error: &StoreError) -> HandoverError {
    tracing::error!(%error, "the store failed for a Bundle part");
    HandoverError::Failed("the store failed".to_owned())
}

/// Calls `each` with every event about `subject`, in log order, a page at
/// a time.
fn each(
    shared: &Shared,
    subject: Subject,
    mut each: impl FnMut(&Recorded<String>),
) -> Result<(), HandoverError> {
    let table = Table::new(Subjects::Tagged {
        known: &events::KINDS,
    });
    let mut after = None;
    loop {
        let page = shared
            .state
            .store()
            .read(|sql| Ok(table.subject_events(sql, subject, after, PAGE)?))
            .map_err(|error| store_failed(&error))?;
        page.iter().for_each(&mut each);
        match page.last() {
            Some(last) if page.len() == PAGE => after = Some((last.at, last.id)),
            _ => return Ok(()),
        }
    }
}

/// `workspace`'s record and sync, folded from its Subject.
pub(super) fn workspace(shared: &Shared, workspace: WorkspaceId) -> Result<Folded, HandoverError> {
    let mut folded = Folded::default();
    let subject = Subject {
        kind: events::WORKSPACE,
        id: workspace.uuid(),
    };
    each(shared, subject, |event| {
        match ensemblr_event::from_json::<WorkspaceEvent>(&event.payload) {
            Ok(WorkspaceEvent::Sync(sync)) => {
                folded.sync = core_sync::fold(std::mem::take(&mut folded.sync), event.id, &sync);
            }
            Ok(read) => {
                folded.workspace = fold_workspace(folded.workspace.take(), workspace, &read);
            }
            Err(error) => {
                tracing::warn!(%error, %workspace, "skipping an unreadable Workspace event");
            }
        }
    })?;
    Ok(folded)
}

/// `project`'s record, folded from its Subject.
pub(super) fn project(
    shared: &Shared,
    project: ProjectId,
) -> Result<Option<Project>, HandoverError> {
    let mut folded = None;
    let subject = Subject {
        kind: events::PROJECT,
        id: project.uuid(),
    };
    each(shared, subject, |event| {
        match ensemblr_event::from_json::<ProjectEvent>(&event.payload) {
            Ok(read) => folded = fold_project(folded.take(), project, &read),
            Err(error) => tracing::warn!(%error, %project, "skipping an unreadable Project event"),
        }
    })?;
    Ok(folded)
}

/// What this Machine keeps about `workspace`'s sync; nothing yet is the
/// default.
pub(super) fn row(shared: &Shared, workspace: WorkspaceId) -> Result<Row, HandoverError> {
    shared
        .state
        .store()
        .read(|sql| {
            let row = sql
                .prepare_cached(
                    "SELECT lease_held, applied_bundle, state_digest FROM workspace_sync \
                     WHERE workspace = ?1",
                )?
                .query_row([workspace.to_string()], |row| {
                    Ok(Row {
                        lease_held: row.get::<_, i64>(0)? != 0,
                        applied: row.get(1)?,
                        digest: row.get(2)?,
                    })
                })
                .optional()?;
            Ok(row.unwrap_or_default())
        })
        .map_err(|error| store_failed(&error))
}

/// Remembers that this Machine holds `digest` of `workspace`, from the part
/// `applied` (the event's id) when it names one, and which part number it
/// wrote last, if it wrote one. The lease's columns stay as they are.
pub(super) fn put_row(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    digest: &[u8],
    applied: Option<&str>,
    uploaded_part: Option<u32>,
) -> Result<(), StoreError> {
    sql.prepare_cached(
        "INSERT INTO workspace_sync (workspace, state_digest, applied_bundle, uploaded_part) \
         VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT (workspace) DO UPDATE SET state_digest = excluded.state_digest, \
         applied_bundle = coalesce(excluded.applied_bundle, applied_bundle), \
         uploaded_part = coalesce(excluded.uploaded_part, uploaded_part)",
    )?
    .execute(params![
        workspace.to_string(),
        digest,
        applied,
        uploaded_part
    ])?;
    Ok(())
}

/// Appends `event` about `workspace`, with `local` in the same
/// transaction.
pub(super) fn record(
    shared: &Shared,
    workspace: WorkspaceId,
    event: SyncEvent,
    local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
) -> Result<(), HandoverError> {
    shared
        .state
        .store()
        .record(
            events::WORKSPACE,
            workspace.uuid(),
            &WorkspaceEvent::Sync(event),
            local,
        )
        .map_err(|error| store_failed(&error))
}

/// Forgets everything the hand-over keeps about `workspace` and `sessions`.
pub(super) fn forget(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    sessions: &[String],
) -> Result<(), StoreError> {
    for table in ["workspace_sync", "context_hashes"] {
        sql.execute(
            &format!("DELETE FROM {table} WHERE workspace = ?1"),
            [workspace.to_string()],
        )?;
    }
    for session in sessions {
        for table in ["transcript_held", "timeline_sent"] {
            sql.execute(
                &format!("DELETE FROM {table} WHERE session = ?1"),
                [session],
            )?;
        }
    }
    Ok(())
}
