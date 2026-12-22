//! The trackers' rows in the local tables (`integrations::local`), never
//! synced (ADR 0113): each Project's GitHub issues, its `github:<project>`
//! row in `tracker_sources`, and this Machine's dismissals.

use std::collections::{HashMap, HashSet};

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::TrackerKey;
use ensemblr_protocol::{Failure, SourceProblem};
use rusqlite::{Connection, params};

use super::github::GhIssue;
use crate::shared::Shared;
use crate::store::StoreError;

/// A cached GitHub issue, as the Backlog reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GithubRow {
    /// The Project whose repository it is in.
    pub(super) project: ProjectId,
    /// `owner/name`.
    pub(super) repo: String,
    /// Whether this row comes from GitLab.
    pub(super) gitlab: bool,
    /// The issue.
    pub(super) issue: GhIssue,
}

/// Where a Project's GitHub source stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SourceRow {
    /// When it last answered.
    pub(super) fetched_at: Option<i64>,
    /// How its last refresh failed.
    pub(super) failure: Option<SourceProblem>,
    /// Since when it fails so.
    pub(super) failure_since: Option<i64>,
}

/// `tracker_sources`' key for `project`'s GitHub source.
fn source_key(shared: &Shared, project: ProjectId) -> String {
    let forge = if crate::state::lock(&shared.integrations.trackers.forges)
        .get(&project)
        .copied()
        == Some(ensemblr_core::forge::Forge::Gitlab)
    {
        "gitlab"
    } else {
        "github"
    };
    format!("{forge}:{project}")
}

/// `tracker_dismissals`' `(source, key)` for `key`.
pub(super) fn dismissal(key: &TrackerKey) -> (String, String) {
    match key {
        TrackerKey::Kaneo { organization, key } => (format!("kaneo:{organization}"), key.clone()),
        TrackerKey::Linear {
            organization,
            issue,
        } => (format!("linear:{organization}"), issue.to_string()),
        TrackerKey::Github { repo, number } => (format!("github:{repo}"), number.to_string()),
        TrackerKey::Gitlab { repo, iid } => (format!("gitlab:{repo}"), iid.to_string()),
    }
}

/// Every cached GitHub issue.
pub(super) fn github_rows(connection: &Connection) -> Result<Vec<GithubRow>, StoreError> {
    let mut rows = connection.prepare(
        "SELECT project, repo, number, title, url, labels_json, author, updated_at, forge
         FROM github_issues",
    )?;
    let rows = rows
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(8)? == "gitlab",
                GhIssue {
                    number: u64::try_from(row.get::<_, i64>(2)?).unwrap_or_default(),
                    title: row.get(3)?,
                    url: row.get(4)?,
                    labels: serde_json::from_str(&row.get::<_, String>(5)?).unwrap_or_default(),
                    author: row.get(6)?,
                    updated_at: row.get(7)?,
                },
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(project, repo, gitlab, issue)| {
            Some(GithubRow {
                project: project.parse().ok()?,
                gitlab,
                repo,
                issue,
            })
        })
        .collect())
}

/// Whether this exact cached issue belongs to `project`.
pub(super) fn has_github_issue(
    shared: &Shared,
    project: ProjectId,
    repo: &str,
    number: u64,
) -> bool {
    has_issue(shared, project, repo, number, "github")
}

/// Returns whether the cached GitLab issue `number` at `repo` belongs to `project`.
pub(super) fn has_gitlab_issue(
    shared: &Shared,
    project: ProjectId,
    repo: &str,
    number: u64,
) -> bool {
    has_issue(shared, project, repo, number, "gitlab")
}

/// Validates `project`, `repo` and `number` against the cache's explicit `forge` discriminator.
fn has_issue(shared: &Shared, project: ProjectId, repo: &str, number: u64, forge: &str) -> bool {
    let number = i64::try_from(number).unwrap_or(i64::MAX);
    shared
        .state
        .store()
        .read(|sql| {
            sql.query_row(
                "SELECT EXISTS(SELECT 1 FROM github_issues \
                 WHERE project = ?1 AND repo = ?2 AND number = ?3 AND forge = ?4)",
                params![project.to_string(), repo, number, forge],
                |row| row.get(0),
            )
            .map_err(StoreError::from)
        })
        .unwrap_or_else(|error| {
            tracing::warn!(%error, %project, repo, number, "couldn't validate a cached forge issue");
            false
        })
}

/// Each Project's GitHub source row.
pub(super) fn sources(
    connection: &Connection,
) -> Result<HashMap<ProjectId, SourceRow>, StoreError> {
    let mut rows = connection.prepare(
        "SELECT source, fetched_at, failure, failure_since FROM tracker_sources
         WHERE source LIKE 'github:%' OR source LIKE 'gitlab:%'",
    )?;
    let rows = rows
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<i64>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<i64>>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(source, fetched_at, failure, failure_since)| {
            let project = source
                .strip_prefix("github:")
                .or_else(|| source.strip_prefix("gitlab:"))?
                .parse()
                .ok()?;
            let failure = failure.and_then(|text| serde_json::from_str(&text).ok());
            Some((
                project,
                SourceRow {
                    fetched_at,
                    failure,
                    failure_since,
                },
            ))
        })
        .collect())
}

/// This Machine's dismissals, as `(source, key)`.
pub(super) fn dismissals(connection: &Connection) -> Result<HashSet<(String, String)>, StoreError> {
    let mut rows = connection.prepare("SELECT source, key FROM tracker_dismissals")?;
    let rows = rows
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<HashSet<_>, _>>()?;
    Ok(rows)
}

/// When each Project's GitHub source last answered; nothing, logged, when
/// the store fails.
pub(super) fn fetched_at(shared: &Shared) -> HashMap<ProjectId, Option<i64>> {
    shared.state.store().read(sources).map_or_else(
        |error| {
            tracing::warn!(%error, "couldn't read the trackers' sources");
            HashMap::new()
        },
        |rows| {
            rows.into_iter()
                .map(|(project, row)| (project, row.fetched_at))
                .collect()
        },
    )
}

/// How `project`'s source failed its last ask, if it did; nothing, logged,
/// when the store fails.
pub(super) fn failure_of(shared: &Shared, project: ProjectId) -> Option<SourceProblem> {
    shared.state.store().read(sources).map_or_else(
        |error| {
            tracing::warn!(%error, "couldn't read the trackers' sources");
            None
        },
        |mut rows| rows.remove(&project).and_then(|row| row.failure),
    )
}

/// `project`'s repository answered `issues`: they replace its rows.
pub(super) fn put_issues(
    shared: &Shared,
    project: ProjectId,
    repo: &str,
    issues: &[GhIssue],
    now: i64,
) {
    let written = shared.state.store().local(|sql| {
        let id = project.to_string();
        sql.execute("DELETE FROM github_issues WHERE project = ?1", params![id])?;
        let mut insert = sql.prepare(
            "INSERT OR REPLACE INTO github_issues
             (project, repo, number, title, url, labels_json, author, updated_at, forge)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for issue in issues {
            let labels = serde_json::to_string(&issue.labels)
                .map_err(|error| StoreError::Encode(error.to_string()))?;
            insert.execute(params![
                id,
                repo,
                i64::try_from(issue.number).unwrap_or(i64::MAX),
                issue.title,
                issue.url,
                labels,
                issue.author,
                issue.updated_at,
                if crate::state::lock(&shared.integrations.trackers.forges)
                    .get(&project)
                    .copied()
                    == Some(ensemblr_core::forge::Forge::Gitlab)
                {
                    "gitlab"
                } else {
                    "github"
                }
            ])?;
        }
        sql.execute(
            "INSERT OR REPLACE INTO tracker_sources (source, fetched_at, failure, failure_since)
             VALUES (?1, ?2, NULL, NULL)",
            params![source_key(shared, project), now],
        )?;
        Ok(())
    });
    if let Err(error) = written {
        tracing::warn!(%error, %project, "couldn't keep the GitHub issues");
    }
}

/// `project`'s refresh failed with `problem`: its rows stay, and it fails
/// so since the first time it did. Uses `shared`'s store and the epoch-millisecond
/// timestamp `now`; returns after recording the failure or logging a write error.
pub(super) fn put_failure(shared: &Shared, project: ProjectId, problem: &SourceProblem, now: i64) {
    let written = shared.state.store().local(|sql| {
        let failure = serde_json::to_string(problem)
            .map_err(|error| StoreError::Encode(error.to_string()))?;
        sql.execute(
            "INSERT INTO tracker_sources (source, fetched_at, failure, failure_since)
             VALUES (?1, NULL, ?2, ?3)
             ON CONFLICT (source) DO UPDATE SET
                 failure_since = CASE WHEN failure IS excluded.failure
                     THEN failure_since ELSE excluded.failure_since END,
                 failure = excluded.failure",
            params![source_key(shared, project), failure, now],
        )?;
        Ok(())
    });
    if let Err(error) = written {
        tracing::warn!(%error, %project, "couldn't keep a GitHub source's failure");
    }
}

/// `project` has no GitHub repository: its rows and its source go.
pub(super) fn forget(shared: &Shared, project: ProjectId) {
    let written = shared.state.store().local(|sql| {
        sql.execute(
            "DELETE FROM github_issues WHERE project = ?1",
            params![project.to_string()],
        )?;
        sql.execute(
            "DELETE FROM tracker_sources WHERE source = ?1",
            params![source_key(shared, project)],
        )?;
        Ok(())
    });
    if let Err(error) = written {
        tracing::warn!(%error, %project, "couldn't forget a Project's GitHub issues");
    }
}

/// Dismisses `key` from this Machine's Backlog, or with `on` false puts it
/// back. Nothing reaches the tracker.
///
/// # Errors
///
/// `internal` when the store fails.
pub(super) fn dismiss(shared: &Shared, key: &TrackerKey, on: bool) -> Result<(), Failure> {
    let (source, key) = dismissal(key);
    let now = chrono::Utc::now().timestamp_millis();
    shared
        .state
        .store()
        .local(|sql| {
            if on {
                sql.execute(
                    "INSERT OR REPLACE INTO tracker_dismissals (source, key, dismissed_at)
                     VALUES (?1, ?2, ?3)",
                    params![source, key, now],
                )?;
            } else {
                sql.execute(
                    "DELETE FROM tracker_dismissals WHERE source = ?1 AND key = ?2",
                    params![source, key],
                )?;
            }
            Ok(())
        })
        .map_err(|error| {
            tracing::warn!(%error, "couldn't keep a dismissal");
            Failure::Internal
        })
}
