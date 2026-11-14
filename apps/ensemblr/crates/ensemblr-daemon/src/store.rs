//! The store: `ensemblr-log`'s log with `LOG_V1` first and the Machine's
//! local tables after it in the same file (ADR 0113, 0117). Records go into
//! the log as events; paths, ports, setup marks, archive locations,
//! personal overrides and Session timelines into the local tables (phase 4,
//! Builder C; the timeline phase 5).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use ensemblr_core::events::{self, ProjectEvent, WorkspaceEvent};
use ensemblr_core::layers::{PersonalSetting, PersonalSettings};
use ensemblr_core::timeline::TimelineEntry;
use ensemblr_core::{Project, ProjectId, SessionId, Workspace, WorkspaceId};
use ensemblr_event::{Recorded, Subject, SubjectKind, SystemClock};
use ensemblr_log::{LOG_V1, Log, LogError, Subjects};
use rusqlite::{Connection, Transaction, params};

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

/// The store's migrations, in order. Append only.
const MIGRATIONS: [&str; 16] = [
    LOG_V1, LOCAL_V1, LOCAL_V2, LOCAL_V3, LOCAL_V4, LOCAL_V5, LOCAL_V6, LOCAL_V7, LOCAL_V8,
    LOCAL_V9, LOCAL_V10, LOCAL_V11, LOCAL_V12, LOCAL_V13, LOCAL_V14, LOCAL_V15,
];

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
    /// Opens the database at `path`, making its directory.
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
        // rusqlite keeps 16 by default, fewer than the daemon's cached
        // queries, so the hot ones were prepared again and again.
        log.connection()
            .set_prepared_statement_cache_capacity(STATEMENT_CACHE);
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

    /// Appends `event` about the Subject `id` of `kind`, and writes `local`
    /// in the same transaction.
    pub(crate) fn record(
        &mut self,
        kind: SubjectKind,
        id: uuid::Uuid,
        event: &impl serde::Serialize,
        local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        let payload =
            ensemblr_event::to_json(event).map_err(|error| StoreError::Encode(error.0))?;
        self.log.write(|write| {
            write.append(Some(Subject { kind, id }), &payload, None)?;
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

    /// Runs `read` on the local tables (phase 6: each part keeps its own
    /// queries beside its code, as `sessions::timeline`'s pages do).
    pub(crate) fn read<T>(
        &self,
        read: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        read(self.log.connection())
    }

    /// Writes only the local tables, in one transaction.
    pub(crate) fn local(
        &mut self,
        work: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        self.log.write(|write| work(write.sql()))
    }
}

/// `path` as the text a local table keeps.
pub(crate) fn text(path: &Path) -> Result<&str, StoreError> {
    path.to_str()
        .ok_or_else(|| StoreError::Encode(format!("{} as UTF-8", path.display())))
}

/// Inserts `place` for `project`.
pub(crate) fn put_project_place(
    sql: &Transaction<'_>,
    project: ProjectId,
    place: &ProjectPlace,
) -> Result<(), StoreError> {
    sql.execute(
        "INSERT INTO project_places (project, path, slug, cloned) VALUES (?1, ?2, ?3, ?4)",
        params![
            project.to_string(),
            text(&place.path)?,
            place.slug,
            place.cloned
        ],
    )?;
    Ok(())
}

/// Forgets `project`'s place and personal overrides.
pub(crate) fn drop_project(sql: &Transaction<'_>, project: ProjectId) -> Result<(), StoreError> {
    forget(
        sql,
        ("project", &project.to_string()),
        &["project_places", "personal_settings"],
    )
}

/// Inserts `place` for `workspace`.
pub(crate) fn put_workspace_place(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    place: &WorkspacePlace,
) -> Result<(), StoreError> {
    sql.execute(
        "INSERT INTO workspace_places (workspace, path, slug, port) VALUES (?1, ?2, ?3, ?4)",
        params![
            workspace.to_string(),
            text(&place.path)?,
            place.slug,
            place.port
        ],
    )?;
    Ok(())
}

/// Forgets everything this Machine keeps about `workspace`.
pub(crate) fn drop_workspace(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
) -> Result<(), StoreError> {
    forget(
        sql,
        ("workspace", &workspace.to_string()),
        &[
            "workspace_places",
            "setup_marks",
            "archives",
            // Phase 10's: comments' places, the pull request, its threads.
            "comment_positions",
            "pr_snapshots",
            "github_threads",
        ],
    )
}

/// Deletes the rows of `tables` whose `column` is `id`.
fn forget(
    sql: &Transaction<'_>,
    (column, id): (&str, &str),
    tables: &[&str],
) -> Result<(), StoreError> {
    for table in tables {
        sql.execute(
            &format!("DELETE FROM {table} WHERE {column} = ?1"),
            params![id],
        )?;
    }
    Ok(())
}

/// Sets `workspace`'s setup mark, or clears it with `None`.
pub(crate) fn put_mark(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    mark: Option<&SetupMark>,
) -> Result<(), StoreError> {
    let id = workspace.to_string();
    match mark {
        Some(mark) => sql.execute(
            "INSERT OR REPLACE INTO setup_marks (workspace, command, fingerprint, completed_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                id,
                mark.command,
                mark.fingerprint.as_slice(),
                mark.completed_at
            ],
        )?,
        None => sql.execute("DELETE FROM setup_marks WHERE workspace = ?1", params![id])?,
    };
    Ok(())
}

/// Sets `workspace`'s archive row.
pub(crate) fn put_archive(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    row: &ArchiveRow,
) -> Result<(), StoreError> {
    let files = row.files_dir.as_deref().map(text).transpose()?;
    let bytes = i64::try_from(row.bytes_reclaimed).unwrap_or(i64::MAX);
    sql.execute(
        "INSERT OR REPLACE INTO archives
         (workspace, directory, snapshot_ref, branch_deleted, files_dir, bytes_reclaimed, archived_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            workspace.to_string(),
            text(&row.directory)?,
            row.snapshot_ref,
            row.branch_deleted,
            files,
            bytes,
            row.archived_at
        ],
    )?;
    Ok(())
}

/// One of `local_settings`' values (phase 15).
pub(crate) fn local_setting(
    connection: &Connection,
    key: &str,
) -> Result<Option<String>, StoreError> {
    let mut statement = connection.prepare("SELECT value FROM local_settings WHERE key = ?1")?;
    let mut rows = statement.query(params![key])?;
    Ok(match rows.next()? {
        Some(row) => Some(row.get(0)?),
        None => None,
    })
}

/// Sets one of `local_settings`' values, or with `None` removes it (phase
/// 15).
pub(crate) fn put_local_setting(
    sql: &Transaction<'_>,
    key: &str,
    value: Option<&str>,
) -> Result<(), StoreError> {
    match value {
        Some(value) => sql.execute(
            "INSERT OR REPLACE INTO local_settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?,
        None => sql.execute("DELETE FROM local_settings WHERE key = ?1", params![key])?,
    };
    Ok(())
}

/// Sets one personal override of `project`, or clears it.
pub(crate) fn put_personal(
    sql: &Transaction<'_>,
    project: ProjectId,
    setting: &PersonalSetting,
) -> Result<(), StoreError> {
    let encoded =
        serde_json::to_value(setting).map_err(|error| StoreError::Encode(error.to_string()))?;
    let key = encoded
        .get("key")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| StoreError::Encode("a personal setting's key".to_owned()))?;
    let value = encoded.get("value").unwrap_or(&serde_json::Value::Null);
    if value.is_null() {
        sql.execute(
            "DELETE FROM personal_settings WHERE project = ?1 AND key = ?2",
            params![project.to_string(), key],
        )?;
    } else {
        sql.execute(
            "INSERT OR REPLACE INTO personal_settings (project, key, value) VALUES (?1, ?2, ?3)",
            params![project.to_string(), key, value.to_string()],
        )?;
    }
    Ok(())
}

/// `(id, path, slug, number)` of every row `sql` selects from a place
/// table, a project's `cloned` or a workspace's `port` being the number.
fn places(
    connection: &Connection,
    sql: &str,
) -> Result<Vec<(String, PathBuf, String, i64)>, StoreError> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get(0)?,
            PathBuf::from(row.get::<_, String>(1)?),
            row.get(2)?,
            row.get(3)?,
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn setup_marks(connection: &Connection) -> Result<HashMap<WorkspaceId, SetupMark>, StoreError> {
    let mut statement = connection
        .prepare("SELECT workspace, command, fingerprint, completed_at FROM setup_marks")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Vec<u8>>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    let mut marks = HashMap::new();
    for row in rows {
        let (id, command, fingerprint, completed_at) = row?;
        if let (Ok(id), Ok(fingerprint)) = (id.parse(), <[u8; 32]>::try_from(fingerprint)) {
            marks.insert(
                id,
                SetupMark {
                    command,
                    fingerprint,
                    completed_at,
                },
            );
        }
    }
    Ok(marks)
}

fn archives(connection: &Connection) -> Result<HashMap<WorkspaceId, ArchiveRow>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT workspace, directory, snapshot_ref, branch_deleted, files_dir, bytes_reclaimed, archived_at
         FROM archives",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            ArchiveRow {
                directory: PathBuf::from(row.get::<_, String>(1)?),
                snapshot_ref: row.get(2)?,
                branch_deleted: row.get(3)?,
                files_dir: row.get::<_, Option<String>>(4)?.map(PathBuf::from),
                bytes_reclaimed: u64::try_from(row.get::<_, i64>(5)?).unwrap_or(0),
                archived_at: row.get(6)?,
            },
        ))
    })?;
    let mut archives = HashMap::new();
    for row in rows {
        let (id, archive) = row?;
        if let Ok(id) = id.parse() {
            archives.insert(id, archive);
        }
    }
    Ok(archives)
}

fn personal_settings(
    connection: &Connection,
) -> Result<HashMap<ProjectId, PersonalSettings>, StoreError> {
    let mut statement = connection.prepare("SELECT project, key, value FROM personal_settings")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut settings: HashMap<ProjectId, PersonalSettings> = HashMap::new();
    for row in rows {
        let (id, key, value) = row?;
        let Ok(id) = id.parse() else { continue };
        let read = serde_json::from_str::<serde_json::Value>(&value).and_then(|value| {
            serde_json::from_value::<PersonalSetting>(
                serde_json::json!({ "key": key, "value": value }),
            )
        });
        match read {
            Ok(setting) => {
                let entry = settings.entry(id).or_default();
                *entry = entry.with(setting);
            }
            Err(error) => {
                tracing::warn!(%error, %id, key, "skipping an unreadable personal setting");
            }
        }
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};

    use super::{
        LOCAL_V10, LOCAL_V15, Store, TimelineRow, drop_workspace, local_setting, put_local_setting,
    };

    const SYNC_TABLES: [&str; 10] = [
        "sync_meta",
        "inbound_waiting",
        "event_epochs",
        "removed_subjects",
        "workspace_sync",
        "context_hashes",
        "transcript_held",
        "timeline_sent",
        "parked_messages",
        "pinned_keys",
    ];

    fn present(connection: &rusqlite::Connection) -> Vec<String> {
        SYNC_TABLES
            .iter()
            .filter(|name| {
                connection
                    .query_row(
                        "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = ?1",
                        [name],
                        |row| row.get::<_, i64>(0),
                    )
                    .unwrap()
                    > 0
            })
            .map(|name| (*name).to_owned())
            .collect()
    }

    #[test]
    fn the_migration_drops_the_sync_tables_a_store_held() {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        connection.execute_batch(LOCAL_V10).unwrap();
        assert_eq!(present(&connection).len(), 10);
        connection.execute_batch(LOCAL_V15).unwrap();
        assert_eq!(present(&connection), Vec::<String>::new());
    }

    #[test]
    fn a_store_opened_fresh_has_no_sync_tables() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("store.sqlite3");
        drop(Store::open(&path).unwrap());
        let connection = rusqlite::Connection::open(&path).unwrap();
        assert_eq!(present(&connection), Vec::<String>::new());
    }

    #[test]
    fn a_dropped_workspace_leaves_no_review_rows() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
        let (gone, kept) = (
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01",
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02",
        );
        let rows = |store: &Store, workspace: &str| -> i64 {
            store
                .read(|sql| {
                    let mut count = 0;
                    for table in ["comment_positions", "pr_snapshots", "github_threads"] {
                        count += sql.query_row(
                            &format!("SELECT count(*) FROM {table} WHERE workspace = ?1"),
                            [workspace],
                            |row| row.get::<_, i64>(0),
                        )?;
                    }
                    Ok(count)
                })
                .unwrap()
        };
        store
            .local(|sql| {
                for (n, workspace) in [gone, kept].into_iter().enumerate() {
                    sql.execute(
                        "INSERT INTO comment_positions (comment, workspace, content, placement) \
                         VALUES (?1, ?2, 'c', 'p')",
                        [format!("comment-{n}"), workspace.to_owned()],
                    )?;
                    sql.execute(
                        "INSERT INTO pr_snapshots (workspace, snapshot, fetched_at) \
                         VALUES (?1, '{}', 1)",
                        [workspace],
                    )?;
                    sql.execute(
                        "INSERT INTO github_threads (workspace, threads, fetched_at) \
                         VALUES (?1, '[]', 1)",
                        [workspace],
                    )?;
                }
                Ok(())
            })
            .unwrap();

        store
            .local(|sql| drop_workspace(sql, gone.parse().unwrap()))
            .unwrap();

        assert_eq!((rows(&store, gone), rows(&store, kept)), (0, 3));
    }

    #[test]
    fn a_local_setting_is_set_replaced_and_removed() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
        let read = |store: &Store| store.read(|sql| local_setting(sql, "root")).unwrap();
        assert_eq!(read(&store), None);
        for value in ["/tmp/a", "/tmp/b"] {
            store
                .local(|sql| put_local_setting(sql, "root", Some(value)))
                .unwrap();
            assert_eq!(read(&store).as_deref(), Some(value));
        }
        store
            .local(|sql| put_local_setting(sql, "root", None))
            .unwrap();
        assert_eq!(read(&store), None);
    }

    #[test]
    fn a_batch_of_timeline_entries_reads_back_in_order() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = Store::open(&directory.path().join("store.sqlite3")).unwrap();
        let session: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap();
        let entry = |seq, text: &str| TimelineEntry {
            seq: TimelineSeq(seq),
            turn: 1,
            at: 1_700_000_000_000,
            parent_call: None,
            kind: EntryKind::Text {
                text: text.to_owned(),
                incomplete: false,
            },
        };
        let entries = [entry(1, "one"), entry(2, "two")];
        let rows: Vec<_> = entries
            .iter()
            .map(|entry| TimelineRow::new(session, entry).unwrap())
            .collect();

        store.append_timeline(&rows).unwrap();

        let mut select = store
            .log
            .connection()
            .prepare("SELECT kind, body FROM timeline WHERE session = ?1 ORDER BY seq")
            .unwrap();
        let read: Vec<(String, TimelineEntry)> = select
            .query_map([session.to_string()], |row| {
                Ok((row.get(0)?, row.get::<_, String>(1)?))
            })
            .unwrap()
            .map(|row| {
                let (kind, body) = row.unwrap();
                (kind, serde_json::from_str(&body).unwrap())
            })
            .collect();
        assert_eq!(
            read,
            [
                ("text".to_owned(), entries[0].clone()),
                ("text".to_owned(), entries[1].clone())
            ]
        );
    }
}
