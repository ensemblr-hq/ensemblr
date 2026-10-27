//! The pull request's local tables (`review::LOCAL`): the last snapshot of
//! each Workspace's pull request, its GitHub threads, and each Project's
//! repository facts. Never synced (ADR 0113); values are JSON.

use ensemblr_core::review::merge::MergeMethod;
use ensemblr_core::review::pr::{GithubThread, PrSnapshot};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::RefreshFailure;
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::shared::Shared;
use crate::store::StoreError;

/// A Project's repository on GitHub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::review) struct Repo {
    /// Its owner.
    pub(in crate::review) owner: String,
    /// Its name.
    pub(in crate::review) name: String,
    /// Its page.
    pub(in crate::review) url: String,
    /// The merge methods it allows, the default first.
    pub(in crate::review) methods: Vec<MergeMethod>,
}

impl Repo {
    /// `owner/name`, for `--repo`.
    pub(in crate::review) fn slug(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }
}

/// A Workspace's stored pull request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::review) struct Stored {
    /// The last good snapshot; `None` when the branch had no pull request.
    pub(in crate::review) snapshot: Option<PrSnapshot>,
    /// When it was taken.
    pub(in crate::review) fetched_at: Option<i64>,
    /// When checks were last seen on it.
    pub(in crate::review) checks_seen_at: Option<i64>,
    /// Why the last refresh failed, if it did.
    pub(in crate::review) failure: Option<RefreshFailure>,
    /// Its GitHub threads.
    pub(in crate::review) threads: Vec<GithubThread>,
    /// When they were read.
    pub(in crate::review) threads_at: Option<i64>,
}

fn encode(value: &impl Serialize) -> Result<String, StoreError> {
    serde_json::to_string(value).map_err(|error| StoreError::Encode(error.to_string()))
}

fn decode<T: for<'de> Deserialize<'de> + Default>(text: Option<&str>) -> T {
    text.and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

/// Reads `workspace`'s row.
fn stored(connection: &Connection, workspace: WorkspaceId) -> Result<Stored, StoreError> {
    let id = workspace.to_string();
    let snapshot = connection
        .query_row(
            "SELECT snapshot, fetched_at, checks_seen_at, failure FROM pr_snapshots
             WHERE workspace = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()?;
    let threads = connection
        .query_row(
            "SELECT threads, fetched_at FROM github_threads WHERE workspace = ?1",
            params![id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    let mut stored = Stored::default();
    if let Some((snapshot, fetched_at, checks_seen_at, failure)) = snapshot {
        stored.snapshot = decode(Some(&snapshot));
        stored.fetched_at = Some(fetched_at);
        stored.checks_seen_at = checks_seen_at;
        stored.failure = decode(failure.as_deref());
    }
    if let Some((threads, at)) = threads {
        stored.threads = decode(Some(&threads));
        stored.threads_at = Some(at);
    }
    Ok(stored)
}

/// `workspace`'s stored pull request; nothing, logged, when the store
/// fails.
pub(in crate::review) fn load(shared: &Shared, workspace: WorkspaceId) -> Stored {
    shared
        .state
        .store()
        .read(|connection| stored(connection, workspace))
        .unwrap_or_else(|error| {
            tracing::warn!(%error, %workspace, "couldn't read the stored pull request");
            Stored::default()
        })
}

/// Writes `workspace`'s pull request row, and its threads when they were
/// read.
pub(in crate::review) fn save(shared: &Shared, workspace: WorkspaceId, stored: &Stored) {
    let written = shared
        .state
        .store()
        .local(|sql| put(sql, workspace, stored));
    if let Err(error) = written {
        tracing::warn!(%error, %workspace, "couldn't keep the pull request's snapshot");
    }
}

fn put(sql: &Transaction<'_>, workspace: WorkspaceId, stored: &Stored) -> Result<(), StoreError> {
    let id = workspace.to_string();
    let failure = stored.failure.as_ref().map(encode).transpose()?;
    sql.execute(
        "INSERT OR REPLACE INTO pr_snapshots
         (workspace, snapshot, fetched_at, checks_seen_at, failure) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            id,
            encode(&stored.snapshot)?,
            stored.fetched_at.unwrap_or_default(),
            stored.checks_seen_at,
            failure
        ],
    )?;
    if let Some(at) = stored.threads_at {
        sql.execute(
            "INSERT OR REPLACE INTO github_threads (workspace, threads, fetched_at)
             VALUES (?1, ?2, ?3)",
            params![id, encode(&stored.threads)?, at],
        )?;
    }
    Ok(())
}

/// `project`'s stored repository facts.
pub(in crate::review) fn repo(shared: &Shared, project: ProjectId) -> Option<Repo> {
    let read = shared.state.store().read(|connection| {
        Ok(connection
            .query_row(
                "SELECT owner, name, url, merge_methods FROM repo_github WHERE project = ?1",
                params![project.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?)
    });
    match read {
        Ok(row) => row.map(|(owner, name, url, methods)| Repo {
            owner,
            name,
            url,
            methods: decode(Some(&methods)),
        }),
        Err(error) => {
            tracing::warn!(%error, %project, "couldn't read the repository's facts");
            None
        }
    }
}

/// Keeps `project`'s repository facts.
pub(in crate::review) fn put_repo(shared: &Shared, project: ProjectId, repo: &Repo, at: i64) {
    let written = shared.state.store().local(|sql| {
        sql.execute(
            "INSERT OR REPLACE INTO repo_github (project, owner, name, url, merge_methods, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                project.to_string(),
                repo.owner,
                repo.name,
                repo.url,
                encode(&repo.methods)?,
                at
            ],
        )?;
        Ok(())
    });
    if let Err(error) = written {
        tracing::warn!(%error, %project, "couldn't keep the repository's facts");
    }
}
