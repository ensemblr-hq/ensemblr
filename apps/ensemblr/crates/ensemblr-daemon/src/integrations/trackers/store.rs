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

impl GithubRow {
    /// Returns the key the Backlog shows this issue under, with the repository
    /// spelled as the Project's source names it.
    pub(super) fn key(&self) -> TrackerKey {
        let repo = self.repo.clone();
        if self.gitlab {
            TrackerKey::Gitlab {
                repo,
                iid: self.issue.number,
            }
        } else {
            TrackerKey::Github {
                repo,
                number: self.issue.number,
            }
        }
    }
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

/// The forge `project`'s remote is on, as `shared` last saw it, GitHub when
/// it saw none, as the store writes it.
fn forge_word(shared: &Shared, project: ProjectId) -> &'static str {
    if crate::state::lock(&shared.integrations.trackers.forges)
        .get(&project)
        .copied()
        == Some(ensemblr_core::forge::Forge::Gitlab)
    {
        "gitlab"
    } else {
        "github"
    }
}

/// `tracker_sources`' key for `project`'s GitHub source.
fn source_key(shared: &Shared, project: ProjectId) -> String {
    format!("{}:{project}", forge_word(shared, project))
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
        "SELECT project, repo, number, title, url, updated_at, forge, forge_id
         FROM github_issues",
    )?;
    let rows = rows
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(6)? == "gitlab",
                GhIssue {
                    number: u64::try_from(row.get::<_, i64>(2)?).unwrap_or_default(),
                    id: row.get(7)?,
                    title: row.get(3)?,
                    url: row.get(4)?,
                    updated_at: row.get(5)?,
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
             (project, repo, number, title, url, labels_json, author, updated_at, forge, forge_id)
             VALUES (?1, ?2, ?3, ?4, ?5, '[]', NULL, ?6, ?7, ?8)",
        )?;
        for issue in issues {
            insert.execute(params![
                id,
                repo,
                i64::try_from(issue.number).unwrap_or(i64::MAX),
                issue.title,
                issue.url,
                issue.updated_at,
                forge_word(shared, project),
                issue.id,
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

/// The issue numbered `number` of `project`'s repository leaves its rows.
pub(super) fn drop_issue(shared: &Shared, project: ProjectId, number: u64) {
    let written = shared.state.store().local(|sql| {
        sql.execute(
            "DELETE FROM github_issues WHERE project = ?1 AND number = ?2",
            params![
                project.to_string(),
                i64::try_from(number).unwrap_or(i64::MAX)
            ],
        )?;
        Ok(())
    });
    if let Err(error) = written {
        tracing::warn!(%error, %project, "couldn't drop a closed issue");
    }
}

/// `project` has no GitHub or GitLab repository: its rows and its source go,
/// under either forge's key, since a restart forgets which one it had.
pub(super) fn forget(shared: &Shared, project: ProjectId) {
    let written = shared.state.store().local(|sql| {
        sql.execute(
            "DELETE FROM github_issues WHERE project = ?1",
            params![project.to_string()],
        )?;
        sql.execute(
            "DELETE FROM tracker_sources WHERE source IN (?1, ?2)",
            params![format!("github:{project}"), format!("gitlab:{project}")],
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
