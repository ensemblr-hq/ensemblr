//! The store: `ensemblr-log`'s log with `LOG_V1` first and the Machine's
//! local tables after it in the same file (ADR 0113, 0117). Records go into
//! the log as events; paths, ports, setup marks, archive locations,
//! personal overrides and Session timelines into the local tables (phase 4,
//! Builder C; the timeline phase 5).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use ensemblr_core::events::{self, ProjectEvent, WorkspaceEvent};
use ensemblr_core::layers::PersonalSettings;
use ensemblr_core::timeline::TimelineEntry;
use ensemblr_core::{Project, ProjectId, SessionId, Workspace, WorkspaceId};
use ensemblr_event::{Recorded, Subject, SubjectKind, SystemClock};
use ensemblr_log::{LOG_V1, Log, LogError, Subjects, Write};
use rusqlite::{Connection, Transaction, params};

mod rows;
mod tables;

use rows::{archives, personal_settings, places, setup_marks};
pub(crate) use rows::{
    drop_project, drop_workspace, local_setting, put_archive, put_local_setting, put_mark,
    put_personal, put_project_place, put_workspace_place, text,
};

/// The Machine's own tables, this Machine's own.
const LOCAL_V1: &str = r"
CREATE TABLE project_places (
    project TEXT PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    slug TEXT NOT NULL UNIQUE,
    cloned INTEGER NOT NULL
) STRICT;

CREATE TABLE workspace_places (
    workspace TEXT PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    slug TEXT NOT NULL,
    port INTEGER NOT NULL UNIQUE
) STRICT;

-- Written only when the setup script exits 0; a restore deletes it.
CREATE TABLE setup_marks (
    workspace TEXT PRIMARY KEY,
    command TEXT NOT NULL,
    fingerprint BLOB NOT NULL,
    completed_at TEXT NOT NULL
) STRICT;

CREATE TABLE archives (
    workspace TEXT PRIMARY KEY,
    directory TEXT NOT NULL,
    snapshot_ref TEXT,
    branch_deleted INTEGER NOT NULL,
    files_dir TEXT,
    bytes_reclaimed INTEGER NOT NULL,
    archived_at TEXT NOT NULL
) STRICT;

-- One personal override per row, its value as JSON.
CREATE TABLE personal_settings (
    project TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (project, key)
) STRICT;
";

/// Every Session's timeline, an entry per row (phase 6 Q4: local, never
/// synced; text still being written is never stored). `body` is the
/// entry's JSON, the other columns what paging and phase 6 look up by.
/// `harness_ref` is the Harness's id for the message, which phase 6 fills
/// to branch a Session.
const LOCAL_V2: &str = r"
CREATE TABLE timeline (
    session TEXT NOT NULL,
    seq INTEGER NOT NULL,
    turn INTEGER NOT NULL,
    kind TEXT NOT NULL,
    parent_call TEXT,
    harness_ref TEXT,
    body TEXT NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY (session, seq)
) STRICT, WITHOUT ROWID;
";

/// Phase 6's local tables. `queued_messages` is a Session's follow-up
/// queue, in order (spec 8: it survives a restart, held); `parked` holds
/// the whole queue. `session_allowances` is what "Allow for this session"
/// remembers ([`ensemblr_core::permission::allowance_key`]).
/// `branch_points` says where a branch at the user prompt `seq` forks: the
/// Harness's point from the prompt's kept replay
/// (`ensemblr_harness::UserMessage::branch_point`); `timeline.harness_ref`
/// stays unused, since the replay comes after the prompt's row.
/// `harness_catalogue` is each Harness's last model list and slash
/// commands, as JSON, so models are offered before a Session runs
/// (Concierge ADR 0094).
const LOCAL_V3: &str = r"
CREATE TABLE queued_messages (
    session TEXT NOT NULL,
    position INTEGER NOT NULL,
    text TEXT NOT NULL,
    parked INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (session, position)
) STRICT, WITHOUT ROWID;

CREATE TABLE branch_points (
    session TEXT NOT NULL,
    seq INTEGER NOT NULL,
    point TEXT NOT NULL,
    PRIMARY KEY (session, seq)
) STRICT, WITHOUT ROWID;

CREATE TABLE session_allowances (
    session TEXT NOT NULL,
    key TEXT NOT NULL,
    PRIMARY KEY (session, key)
) STRICT, WITHOUT ROWID;

CREATE TABLE harness_catalogue (
    harness TEXT PRIMARY KEY,
    models TEXT NOT NULL,
    commands TEXT NOT NULL,
    probed_at INTEGER NOT NULL
) STRICT;
";

/// Phase 9: the Shells that come back after a restart, one row from start
/// to close; this Machine's own. Script runs never come back, so they
/// have none. `kind` is `shell`; an `agent:<harness>` row an older build
/// wrote is dropped at the next start (ADR 0141).
const LOCAL_V4: &str = r"
CREATE TABLE terminals (
    id TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    kind TEXT NOT NULL,
    ordinal INTEGER NOT NULL,
    created_at TEXT NOT NULL
) STRICT;
CREATE INDEX terminals_by_workspace ON terminals (workspace);
";

/// Phase 10: review's local tables, kept beside the code that reads them.
const LOCAL_V5: &str = crate::review::LOCAL;

/// This Machine's own settings that aren't `config.json`'s (phase 15
/// Q11, Q12): `root`, the root the user chose; `open_in.primary`, the Open
/// in target used last; `gh.last_owner`, the owner Quick start used last.
const LOCAL_V6: &str = r"
CREATE TABLE local_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
";

/// Phase 8's: a queued message keeps its attachments, as the JSON of its
/// `ensemblr_core::message::Message`; a phase 6 row's is NULL, its text
/// alone.
const LOCAL_V7: &str = r"
ALTER TABLE queued_messages ADD COLUMN message TEXT;
";

/// Each chat's linked directories (phase 11, Q14): local, since paths
/// are per Machine; the recents are the newest by `added_at`.
const LOCAL_V8: &str = r"
CREATE TABLE session_links (
    session TEXT NOT NULL,
    position INTEGER NOT NULL,
    path TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (session, position)
) STRICT;
";

/// Phase 12: the control layer's guardrail ledger, kept beside the code
/// that reads it.
const LOCAL_V9: &str = crate::control::ledger::LOCAL;

/// Phase 16: sync's local tables, dropped by `LOCAL_V15`.
const LOCAL_V10: &str = r"
CREATE TABLE sync_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

CREATE TABLE inbound_waiting (
    machine TEXT NOT NULL,
    sequence INTEGER NOT NULL,
    envelope TEXT NOT NULL,
    PRIMARY KEY (machine, sequence)
) STRICT;

CREATE TABLE event_epochs (
    sequence INTEGER PRIMARY KEY,
    epoch INTEGER NOT NULL
) STRICT;

CREATE TABLE removed_subjects (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    removed_at INTEGER NOT NULL,
    PRIMARY KEY (kind, id)
) STRICT;

CREATE TABLE workspace_sync (
    workspace TEXT PRIMARY KEY,
    lease_held INTEGER NOT NULL DEFAULT 0,
    lease_number INTEGER,
    applied_bundle TEXT,
    uploaded_part INTEGER,
    state_digest BLOB
) STRICT;

CREATE TABLE context_hashes (
    workspace TEXT NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    mtime_ns INTEGER NOT NULL,
    hash TEXT NOT NULL,
    PRIMARY KEY (workspace, path)
) STRICT;

CREATE TABLE transcript_held (
    session TEXT PRIMARY KEY,
    bytes INTEGER NOT NULL,
    hash TEXT NOT NULL,
    parts TEXT NOT NULL
) STRICT;

CREATE TABLE timeline_sent (
    session TEXT PRIMARY KEY,
    through INTEGER NOT NULL
) STRICT;

CREATE TABLE parked_messages (
    workspace TEXT NOT NULL,
    position INTEGER NOT NULL,
    session TEXT NOT NULL,
    message TEXT NOT NULL,
    parked_at INTEGER NOT NULL,
    PRIMARY KEY (workspace, position)
) STRICT;

CREATE TABLE pinned_keys (
    account TEXT PRIMARY KEY,
    public_key TEXT NOT NULL,
    fingerprint TEXT NOT NULL
) STRICT;
";

/// Phase 14: the integrations' local tables, kept beside the code that
/// reads them.
const LOCAL_V11: &str = crate::integrations::local::LOCAL;

/// Each chat's Connector settings (ADR 0145), kept beside the code that
/// reads them.
const LOCAL_V12: &str = crate::connectors::LOCAL;

/// A cached Linear issue keeps its workflow state's name, kept beside the
/// code that reads it.
const LOCAL_V13: &str = crate::integrations::local::LOCAL_STATE_NAME;

/// The Infisical projects the user linked through Ensemblr (ADR 0175),
/// kept beside the code that reads them.
const LOCAL_V14: &str = crate::integrations::local::LOCAL_APPROVED;

/// Phase 19: Workspace sync is gone (ADR 0189); its tables go with it.
const LOCAL_V15: &str = r"
DROP TABLE IF EXISTS sync_meta;
DROP TABLE IF EXISTS inbound_waiting;
DROP TABLE IF EXISTS event_epochs;
DROP TABLE IF EXISTS removed_subjects;
DROP TABLE IF EXISTS workspace_sync;
DROP TABLE IF EXISTS context_hashes;
DROP TABLE IF EXISTS transcript_held;
DROP TABLE IF EXISTS timeline_sent;
DROP TABLE IF EXISTS parked_messages;
DROP TABLE IF EXISTS pinned_keys;
";

/// Phase 19's Move ledgers (ADR 0194), kept across restarts so `Status`
/// still answers: `moves_out` on the source, `moves_in` on the target.
/// `state` is the text of `MoveState` (out) or of the arrival's state (in);
/// `manifest` is the package's manifest as JSON; `created` is the JSON list
/// of what `Apply` made, so a discard undoes exactly that; `at` is Unix
/// seconds of the last change.
const LOCAL_V16: &str = r"
CREATE TABLE moves_out (
    mv TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    target TEXT NOT NULL,
    state TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;

CREATE TABLE moves_in (
    mv TEXT PRIMARY KEY,
    workspace TEXT NOT NULL,
    source TEXT NOT NULL,
    state TEXT NOT NULL,
    manifest TEXT NOT NULL,
    created TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;
";

/// The store's migrations, in order. Append only.
const MIGRATIONS: [&str; 27] = [
    LOG_V1,
    LOCAL_V1,
    LOCAL_V2,
    LOCAL_V3,
    LOCAL_V4,
    LOCAL_V5,
    LOCAL_V6,
    LOCAL_V7,
    LOCAL_V8,
    LOCAL_V9,
    LOCAL_V10,
    LOCAL_V11,
    LOCAL_V12,
    LOCAL_V13,
    LOCAL_V14,
    LOCAL_V15,
    LOCAL_V16,
    // The Fleet's list (phase 19, D2); its SQL is beside its code.
    crate::fleet::MIGRATION,
    // The process groups the daemon started (ADR 0203).
    crate::leftovers::MIGRATION,
    crate::compute_queue::history::MIGRATION,
    // Phase 27: both forges' repositories and Backlog issues (ADR 0239).
    crate::review::LOCAL_FORGE,
    crate::integrations::local::LOCAL_FORGE,
    crate::control::notifications::MIGRATION,
    crate::automation::store::MIGRATION,
    crate::integrations::kaneo::MIGRATION,
    crate::integrations::local::LOCAL_FLEET,
    crate::integrations::local::LOCAL_ISSUE_LINKS,
];

/// The schema written as SQLite's `user_version` after applying all migrations.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the migration list is a small static array"
)]
pub(crate) const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

/// How many events the startup fold reads at once, so the daemon never
/// holds a whole history.
const PAGE: usize = 512;

/// Where a Project's checkout is on this Machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectPlace {
    /// The checkout's root.
    pub(crate) path: PathBuf,
    /// Its folder under `workspaces/`.
    pub(crate) slug: String,
    /// Whether Ensemblr cloned it.
    pub(crate) cloned: bool,
}

/// Where a Workspace's worktree is on this Machine, and its port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WorkspacePlace {
    /// The worktree.
    pub(crate) path: PathBuf,
    /// Its folder: the slug of the name it was created with, or its
    /// placeholder.
    pub(crate) slug: String,
    /// Its `ENSEMBLR_PORT`.
    pub(crate) port: u16,
}

/// The last setup run that exited 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SetupMark {
    /// The command it ran.
    pub(crate) command: String,
    /// The fingerprint after it.
    pub(crate) fingerprint: [u8; 32],
    /// When it finished, RFC 3339.
    pub(crate) completed_at: String,
}

/// Where an archive put what it kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ArchiveRow {
    /// `archived-contexts/<project>/<workspace>-<timestamp>`.
    pub(crate) directory: PathBuf,
    /// `refs/ensemblr/archived/<id>`, whenever there was a worktree to
    /// snapshot (ADR 0173).
    pub(crate) snapshot_ref: Option<String>,
    /// Whether the cut branch was deleted.
    pub(crate) branch_deleted: bool,
    /// Where the gitignored files it kept are.
    pub(crate) files_dir: Option<PathBuf>,
    /// What removing the worktree freed.
    pub(crate) bytes_reclaimed: u64,
    /// When, RFC 3339.
    pub(crate) archived_at: String,
}

/// Everything the store holds, as the daemon starts.
#[derive(Debug, Default)]
pub(crate) struct Contents {
    /// Every Project, its place and its personal overrides.
    pub(crate) projects: BTreeMap<ProjectId, (Project, Option<ProjectPlace>, PersonalSettings)>,
    /// Every Workspace and its place.
    pub(crate) workspaces: BTreeMap<WorkspaceId, (Workspace, Option<WorkspacePlace>)>,
    /// Setup marks by Workspace.
    pub(crate) marks: HashMap<WorkspaceId, SetupMark>,
    /// Archives by Workspace.
    pub(crate) archives: HashMap<WorkspaceId, ArchiveRow>,
}

/// One timeline entry as its row holds it, encoded once, on the Session's
/// actor, and written later in a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TimelineRow {
    session: SessionId,
    seq: i64,
    turn: u32,
    kind: &'static str,
    parent_call: Option<String>,
    at: i64,
    body: String,
}

impl TimelineRow {
    /// `entry` of `session`, encoded.
    pub(crate) fn new(session: SessionId, entry: &TimelineEntry) -> Result<Self, StoreError> {
        Ok(Self {
            session,
            seq: i64::try_from(entry.seq.0)
                .map_err(|error| StoreError::Encode(error.to_string()))?,
            turn: entry.turn,
            kind: entry.kind.code(),
            parent_call: entry.parent_call.clone(),
            at: entry.at,
            body: serde_json::to_string(entry)
                .map_err(|error| StoreError::Encode(error.to_string()))?,
        })
    }

    /// What the entry weighs, as its JSON.
    pub(crate) const fn bytes(&self) -> usize {
        self.body.len()
    }
}

/// Why the store failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum StoreError {
    /// The log failed.
    #[error(transparent)]
    Log(#[from] LogError),
    /// A local table failed.
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    /// Something couldn't be written as JSON, or a path as text.
    #[error("couldn't encode {0}")]
    Encode(String),
    /// What a write commits with no longer lets it.
    #[error("nothing was written: {0}")]
    Refused(&'static str),
}

/// How many prepared statements the store's connection keeps: room for
/// every query the daemon caches, with some to spare.
const STATEMENT_CACHE: usize = 64;

/// The store.
#[derive(Debug)]
pub(crate) struct Store {
    log: Log,
}

impl Store {
    /// Opens the database at `path`, making its directory and applying its migrations.
    pub(crate) fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| StoreError::Encode(error.to_string()))?;
        }
        let log = Log::open(
            path,
            &MIGRATIONS,
            Subjects::Tagged {
                known: &events::KINDS,
            },
            SystemClock,
        )?;
        log.connection()
            .set_prepared_statement_cache_capacity(STATEMENT_CACHE);
        crate::integrations::local::add_forge_id(log.connection())?;
        tables::add(log.connection())?;
        Ok(Self { log })
    }

    /// Folds every event and reads every local row.
    pub(crate) fn contents(&self) -> Result<Contents, StoreError> {
        let connection = self.log.connection();
        let mut contents = Contents::default();
        let mut projects = BTreeMap::new();
        self.each(events::PROJECT, |event| {
            let id = ProjectId::from_uuid(event.0);
            let folded = match ensemblr_event::from_json::<ProjectEvent>(event.1) {
                Ok(read) => events::fold_project(projects.remove(&id), id, &read),
                Err(error) => {
                    tracing::warn!(%error, %id, "skipping an unreadable Project event");
                    projects.remove(&id)
                }
            };
            if let Some(project) = folded {
                projects.insert(id, project);
            }
        })?;
        let mut workspaces = BTreeMap::new();
        self.each(events::WORKSPACE, |event| {
            let id = WorkspaceId::from_uuid(event.0);
            let folded = match ensemblr_event::from_json::<WorkspaceEvent>(event.1) {
                Ok(read) => events::fold_workspace(workspaces.remove(&id), id, &read),
                Err(error) => {
                    tracing::warn!(%error, %id, "skipping an unreadable Workspace event");
                    workspaces.remove(&id)
                }
            };
            if let Some(workspace) = folded {
                workspaces.insert(id, workspace);
            }
        })?;
        let mut personal = personal_settings(connection)?;
        let mut project_places: HashMap<ProjectId, ProjectPlace> = places(
            connection,
            "SELECT project, path, slug, cloned FROM project_places",
        )?
        .into_iter()
        .filter_map(|(id, path, slug, cloned)| {
            let place = ProjectPlace {
                path,
                slug,
                cloned: cloned != 0,
            };
            Some((id.parse().ok()?, place))
        })
        .collect();
        contents.projects = projects
            .into_iter()
            .map(|(id, project)| {
                let place = project_places.remove(&id);
                let settings = personal.remove(&id).unwrap_or_default();
                (id, (project, place, settings))
            })
            .collect();
        let mut workspace_places: HashMap<WorkspaceId, WorkspacePlace> = places(
            connection,
            "SELECT workspace, path, slug, port FROM workspace_places",
        )?
        .into_iter()
        .filter_map(|(id, path, slug, port)| {
            let port = u16::try_from(port).ok()?;
            Some((id.parse().ok()?, WorkspacePlace { path, slug, port }))
        })
        .collect();
        contents.workspaces = workspaces
            .into_iter()
            .map(|(id, workspace)| (id, (workspace, workspace_places.remove(&id))))
            .collect();
        contents.marks = setup_marks(connection)?;
        contents.archives = archives(connection)?;
        Ok(contents)
    }

    /// Calls `each` with the subject id and payload of every event of
    /// `kind`, in log order, a page at a time (phase 10's review records
    /// fold their own events through it).
    pub(crate) fn each(
        &self,
        kind: SubjectKind,
        mut each: impl FnMut((uuid::Uuid, &str)),
    ) -> Result<(), StoreError> {
        let connection = self.log.connection();
        let mut after = None;
        loop {
            let page: Vec<Recorded<String>> = self
                .log
                .table()
                .kind_events(connection, kind, after, PAGE)?;
            for event in &page {
                if let Some(subject) = event.subject {
                    each((subject.id, &event.payload));
                }
            }
            match page.last() {
                Some(last) if page.len() == PAGE => after = Some((last.at, last.id)),
                _ => return Ok(()),
            }
        }
    }

    /// Every event of `subject`, in log order, a page at a time (phase 19's
    /// Move sends a Workspace's whole Subject).
    pub(crate) fn subject_events(
        &self,
        subject: Subject,
    ) -> Result<Vec<Recorded<String>>, StoreError> {
        let connection = self.log.connection();
        let mut events = Vec::new();
        let mut after = None;
        loop {
            let page = self
                .log
                .table()
                .subject_events(connection, subject, after, PAGE)?;
            let full = page.len() == PAGE;
            after = page.last().map(|last| (last.at, last.id));
            events.extend(page);
            if !full {
                return Ok(events);
            }
        }
    }

    /// Runs `work` in one log transaction: it may append this Machine's own
    /// events and take in another Machine's, and write local rows through
    /// `Write::sql`. Everything commits together, or nothing does.
    pub(crate) fn write<T>(
        &mut self,
        work: impl FnOnce(&mut Write<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        self.log.write(work)
    }

    /// Appends `event` about the Subject `id` of `kind`, and writes `local`
    /// in the same transaction.
    pub(crate) fn record(
        &mut self,
        kind: SubjectKind,
        id: uuid::Uuid,
        event: &impl serde::Serialize,
        local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        self.record_events(kind, id, std::slice::from_ref(event), local)
    }

    /// Appends `events` about the Subject `id` of `kind` and writes `local`
    /// in one transaction, preserving their order.
    pub(crate) fn record_events(
        &mut self,
        kind: SubjectKind,
        id: uuid::Uuid,
        events: &[impl serde::Serialize],
        local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        self.log.write(|write| {
            for event in events {
                let payload =
                    ensemblr_event::to_json(event).map_err(|error| StoreError::Encode(error.0))?;
                write.append(Some(Subject { kind, id }), &payload)?;
            }
            local(write.sql())
        })
    }

    /// Appends `rows` to the timeline in one transaction: one commit, so
    /// one fsync, for a whole batch.
    pub(crate) fn append_timeline(&mut self, rows: &[TimelineRow]) -> Result<(), StoreError> {
        self.local(|sql| {
            let mut insert = sql.prepare_cached(
                "INSERT INTO timeline (session, seq, turn, kind, parent_call, body, at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for row in rows {
                insert.execute(params![
                    row.session.to_string(),
                    row.seq,
                    row.turn,
                    row.kind,
                    row.parent_call,
                    row.body,
                    row.at
                ])?;
            }
            Ok(())
        })
    }

    /// Commits one prompt row, retrying SQLite lock errors within five seconds.
    pub(crate) fn append_prompt(&mut self, row: &TimelineRow) -> Result<(), StoreError> {
        use std::time::{Duration, Instant};

        const LIMIT: Duration = Duration::from_secs(5);
        const POLL: Duration = Duration::from_millis(25);
        let deadline = Instant::now() + LIMIT;
        self.log.connection().busy_timeout(Duration::ZERO)?;
        let result = loop {
            let result = self.append_timeline(std::slice::from_ref(row));
            let busy = match &result {
                Err(StoreError::Sql(error) | StoreError::Log(LogError::Database(error))) => {
                    matches!(
                        error.sqlite_error_code(),
                        Some(
                            rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                        )
                    )
                }
                _ => false,
            };
            let left = deadline.saturating_duration_since(Instant::now());
            if !busy || left.is_zero() {
                break result;
            }
            std::thread::sleep(left.min(POLL));
        };
        if let Err(error) = self.log.connection().busy_timeout(LIMIT) {
            tracing::error!(%error, "couldn't restore the timeline writer's busy timeout");
        }
        result
    }

    /// Removes a prepared prompt in `session` at `seq` after a definite delivery failure.
    pub(crate) fn forget_unsent_prompt(
        &mut self,
        session: SessionId,
        seq: u64,
        after: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        let seq = i64::try_from(seq).map_err(|error| StoreError::Encode(error.to_string()))?;
        self.local(|sql| {
            sql.execute(
                "DELETE FROM timeline WHERE session = ?1 AND seq = ?2 AND kind = 'user_prompt'",
                params![session.to_string(), seq],
            )?;
            after(sql)
        })
    }

    /// Runs `read` on the local tables (phase 6: each part keeps its own
    /// queries beside its code, as `sessions::timeline`'s pages do).
    pub(crate) fn read<T>(
        &self,
        read: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        read(self.log.connection())
    }

    /// Writes only the local tables, in one transaction.
    pub(crate) fn local<T>(
        &mut self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        self.log.write(|write| work(write.sql()))
    }
}

#[cfg(test)]
mod tests;
