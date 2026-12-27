//! `linear_issues`, `linear_metadata` and the `linear:<account>` rows of
//! `tracker_sources`: the cache every read merges from. A row's `scopes`
//! is the mask of the syncs that saw it; one whose mask reaches 0 goes.

use std::collections::HashSet;

use ensemblr_core::integrations::{
    IssueState, LinearAccountId, LinearIssueId, LinearOrganizationId, LinearProjectRef,
    LinearTeamId, Person, TeamRef, TrackerIssue, TrackerKey,
};
use ensemblr_linear::model::{Issue, Metadata, ProjectRef};
use rusqlite::{OptionalExtension as _, Row as SqlRow, Transaction, params};

use super::accounts::Row as Account;
use crate::integrations::local::{SCOPE_SEARCH, SCOPE_STARTED, SCOPE_UNSTARTED, SCOPE_WINDOW};
use crate::shared::Shared;
use crate::store::StoreError;

/// The scopes that survive a change of state.
const KEPT: i64 = SCOPE_WINDOW | SCOPE_SEARCH;

/// The scope an issue in workflow type `kind` belongs to by its state.
pub(super) fn scope_of(kind: &str) -> i64 {
    match kind {
        "backlog" | "unstarted" => SCOPE_UNSTARTED,
        "started" => SCOPE_STARTED,
        _ => 0,
    }
}

/// Linear's priority as its 0..=4 scale.
pub(super) fn priority(value: f64) -> u8 {
    (0..=4_u8)
        .find(|level| (f64::from(*level) - value).abs() < 0.5)
        .unwrap_or(0)
}

/// Writes `issues` for `account` with their state-derived scopes and
/// `bits`. Reports whether the cache changed.
pub(super) fn upsert(
    shared: &Shared,
    account: LinearAccountId,
    issues: &[Issue],
    bits: i64,
) -> Result<bool, StoreError> {
    let mut changed = false;
    shared.state.store().local(|sql| {
        for issue in issues {
            changed |= upsert_one(sql, account, issue, bits)?;
        }
        Ok(())
    })?;
    Ok(changed)
}

/// Applies an issue observation to the account in `sql`. Archived or trashed
/// issues remove older rows. Older live issues only add the requested `bits`
/// that are not state memberships: the held row's state decides those.
/// Returns whether the cache changed.
fn upsert_one(
    sql: &Transaction<'_>,
    account: LinearAccountId,
    issue: &Issue,
    bits: i64,
) -> Result<bool, StoreError> {
    let account = account.to_string();
    if issue.archived_at.is_some() || issue.trashed == Some(true) {
        return Ok(sql.execute(
            "DELETE FROM linear_issues WHERE account = ?1 AND id = ?2 AND updated_at <= ?3",
            params![account, issue.id, issue.updated_at],
        )? != 0);
    }
    let held: Option<(String, i64)> = sql
        .query_row(
            "SELECT updated_at, scopes FROM linear_issues WHERE account = ?1 AND id = ?2",
            params![account, issue.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if held
        .as_ref()
        .is_some_and(|(updated, _)| *updated > issue.updated_at)
    {
        return Ok(sql.execute(
            "UPDATE linear_issues SET scopes = scopes | ?3 \
             WHERE account = ?1 AND id = ?2 AND scopes & ?3 != ?3",
            params![account, issue.id, bits & KEPT],
        )? != 0);
    }
    let before = held.as_ref().map_or(0, |held| held.1);
    let scopes = (before & KEPT) | scope_of(&issue.state.kind) | bits;
    if scopes == 0 {
        return Ok(sql.execute(
            "DELETE FROM linear_issues WHERE account = ?1 AND id = ?2",
            params![account, issue.id],
        )? != 0);
    }
    let changed = sql.execute(
        "INSERT INTO linear_issues (account, id, identifier, team_id, team_key, title, state_id, \
         state_type, priority, assignee_id, assignee_name, project_name, url, branch_name, \
         updated_at, scopes, state_name, project_id) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18) \
         ON CONFLICT(account, id) DO UPDATE SET identifier = excluded.identifier, \
         team_id = excluded.team_id, team_key = excluded.team_key, title = excluded.title, \
         state_id = excluded.state_id, state_type = excluded.state_type, \
         state_name = excluded.state_name, \
         priority = excluded.priority, assignee_id = excluded.assignee_id, \
         assignee_name = excluded.assignee_name, project_name = excluded.project_name, \
         project_id = excluded.project_id, \
         url = excluded.url, branch_name = excluded.branch_name, updated_at = excluded.updated_at, \
         scopes = excluded.scopes \
         WHERE (identifier, team_id, team_key, title, state_id, state_type, priority, assignee_id, \
                assignee_name, project_name, url, branch_name, updated_at, scopes, state_name, project_id) \
         IS NOT (?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        params![
            account,
            issue.id,
            issue.identifier,
            issue.team.id,
            issue.team.key,
            issue.title,
            issue.state.id,
            issue.state.kind,
            i64::from(priority(issue.priority)),
            issue.assignee.as_ref().map(|user| user.id.as_str()),
            issue.assignee.as_ref().map(|user| user.name.as_str()),
            issue
                .project
                .as_ref()
                .and_then(|project| project.name.as_deref()),
            issue.url,
            issue.branch_name,
            issue.updated_at,
            scopes,
            issue.state.name,
            issue
                .project
                .as_ref()
                .and_then(|project| project.id.as_deref()),
        ],
    )?;
    Ok(changed != 0)
}

/// Clears `bit` on unseen rows in the account's covered timestamp range.
/// Reports whether any row lost the scope or was removed.
pub(super) fn prune(
    shared: &Shared,
    account: LinearAccountId,
    bit: i64,
    seen: &HashSet<String>,
    oldest: Option<&str>,
    newest: &str,
) -> Result<bool, StoreError> {
    let account = account.to_string();
    let mut changed = false;
    shared.state.store().local(|sql| {
        let held: Vec<String> = {
            let mut statement = sql.prepare(
                "SELECT id FROM linear_issues WHERE account = ?1 AND scopes & ?2 != 0 \
                 AND (?3 IS NULL OR updated_at >= ?3) AND updated_at <= ?4",
            )?;
            let ids =
                statement.query_map(params![account, bit, oldest, newest], |row| row.get(0))?;
            ids.collect::<Result<_, _>>()?
        };
        for id in held.iter().filter(|id| !seen.contains(*id)) {
            changed = true;
            sql.execute(
                "UPDATE linear_issues SET scopes = scopes & ~?3 WHERE account = ?1 AND id = ?2",
                params![account, id, bit],
            )?;
        }
        sql.execute(
            "DELETE FROM linear_issues WHERE account = ?1 AND scopes = 0",
            params![account],
        )?;
        Ok(())
    })?;
    Ok(changed)
}

/// The rows in `shared` of `accounts` with `bit` (any scope for 0), of `team` if
/// one, most recently updated first. Window is capped per account before
/// filtering by team.
pub(super) fn rows(
    shared: &Shared,
    accounts: &[Account],
    bit: i64,
    team: Option<&LinearTeamId>,
) -> Vec<TrackerIssue> {
    rows_in_projects(shared, accounts, bit, team)
        .into_iter()
        .map(|(issue, _)| issue)
        .collect()
}

/// [`rows`] of `shared` for `accounts`, `bit` and `team`, each with the Linear
/// project it is in, for the Issue links that name one (ADR 0278).
pub(super) fn rows_in_projects(
    shared: &Shared,
    accounts: &[Account],
    bit: i64,
    team: Option<&LinearTeamId>,
) -> Vec<(TrackerIssue, Option<LinearProjectRef>)> {
    let mask = if bit == 0 { -1 } else { bit };
    let read = shared.state.store().read(|db| {
        let mut statement = db.prepare(
            "SELECT id, identifier, team_id, team_key, title, state_type, priority, assignee_id, \
             assignee_name, project_name, url, updated_at, state_name, project_id FROM ( \
                 SELECT * FROM linear_issues WHERE account = ?1 AND scopes & ?2 != 0 \
                 ORDER BY updated_at DESC, id LIMIT ?4 \
             ) WHERE (?3 IS NULL OR team_id = ?3) ORDER BY updated_at DESC, id",
        )?;
        let mut found = Vec::new();
        let limit = if bit == SCOPE_WINDOW {
            i64::from(super::sync::WINDOW_CAP)
        } else {
            -1
        };
        for account in accounts {
            let rows = statement.query_map(
                params![
                    account.id.to_string(),
                    mask,
                    team.map(LinearTeamId::as_str),
                    limit
                ],
                |row| {
                    let project = project_ref(row.get(13)?, row.get(9)?);
                    Ok((
                        tracker_issue(account, row)?,
                        project.map(super::project_ref),
                    ))
                },
            )?;
            for row in rows {
                found.push(row?);
            }
        }
        Ok(found)
    });
    let mut found = read.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read the Linear cache");
        Vec::new()
    });
    found.sort_by(|(a, _), (b, _)| b.updated_at.cmp(&a.updated_at));
    found
}

/// Returns the cached `row` of `account`'s query as a list lists it.
///
/// # Errors
///
/// The column that couldn't be read.
fn tracker_issue(account: &Account, row: &SqlRow<'_>) -> rusqlite::Result<TrackerIssue> {
    let state: String = row.get(5)?;
    let assignee = match (
        row.get::<_, Option<String>>(7)?,
        row.get::<_, Option<String>>(8)?,
    ) {
        (Some(id), name) => Some(Person {
            name: name.unwrap_or_else(|| id.clone()),
            id,
        }),
        _ => None,
    };
    Ok(TrackerIssue {
        key: TrackerKey::Linear {
            organization: account.organization.clone(),
            issue: LinearIssueId::new(row.get::<_, String>(0)?),
        },
        identifier: row.get(1)?,
        title: row.get(4)?,
        url: row.get(10)?,
        container: Some(
            TeamRef {
                id: LinearTeamId::new(row.get::<_, String>(2)?),
                key: row.get(3)?,
            }
            .into(),
        ),
        project_name: row.get(9)?,
        priority: u8::try_from(row.get::<_, i64>(6)?).unwrap_or(0),
        state: super::mapping::of_linear(&state).unwrap_or(IssueState::Backlog),
        state_name: row.get(12)?,
        assignee,
        viewer: Some(account.viewer_id.clone()),
        owner: Some(ensemblr_core::integrations::IssueOwner {
            id: account.organization.to_string(),
            name: account.organization_name.clone(),
        }),
        account: Some(account.id.into()),
        takers: Vec::new(),
        updated_at: row.get(11)?,
    })
}

/// Replaces the account's search membership, keeping returned hits that
/// already have fresher rows. Reports whether any cache row changed.
pub(super) fn replace_search(
    shared: &Shared,
    account: LinearAccountId,
    issues: &[Issue],
) -> Result<bool, StoreError> {
    let hits: HashSet<&str> = issues.iter().map(|issue| issue.id.as_str()).collect();
    let mut changed = false;
    shared.state.store().local(|sql| {
        let account_text = account.to_string();
        let mut statement =
            sql.prepare("SELECT id FROM linear_issues WHERE account = ?1 AND scopes & ?2 != 0")?;
        let ids = statement
            .query_map(params![account_text, SCOPE_SEARCH], |row| {
                row.get::<_, String>(0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for id in ids.iter().filter(|id| !hits.contains(id.as_str())) {
            changed |= sql.execute(
                "UPDATE linear_issues SET scopes = scopes & ~?3 WHERE account = ?1 AND id = ?2",
                params![account_text, id, SCOPE_SEARCH],
            )? != 0;
        }
        sql.execute(
            "DELETE FROM linear_issues WHERE account = ?1 AND scopes = 0",
            [&account_text],
        )?;
        for issue in issues {
            changed |= upsert_one(sql, account, issue, SCOPE_SEARCH)?;
        }
        Ok(())
    })?;
    Ok(changed)
}

/// `account`'s tables as last fetched, with when (ms since the epoch).
pub(super) fn metadata(shared: &Shared, account: LinearAccountId) -> Option<(Metadata, i64)> {
    let read = shared.state.store().read(|db| {
        Ok(db
            .query_row(
                "SELECT json, fetched_at FROM linear_metadata WHERE account = ?1",
                params![account.to_string()],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()?)
    });
    let (json, at) = read.ok().flatten()?;
    serde_json::from_str(&json)
        .ok()
        .map(|metadata| (metadata, at))
}

/// Keeps `metadata` as `account`'s tables.
pub(super) fn put_metadata(
    shared: &Shared,
    account: LinearAccountId,
    metadata: &Metadata,
) -> Result<(), StoreError> {
    let json =
        serde_json::to_string(metadata).map_err(|error| StoreError::Encode(error.to_string()))?;
    shared.state.store().local(|sql| {
        sql.execute(
            "INSERT OR REPLACE INTO linear_metadata (account, json, fetched_at) VALUES (?1, ?2, ?3)",
            params![account.to_string(), json, super::now_ms()],
        )?;
        Ok(())
    })
}

/// The `linear:<account>` row of `tracker_sources`: when it last answered,
/// how it last failed (a `TrackerProblem` as JSON) and since when.
pub(super) fn source(
    shared: &Shared,
    account: LinearAccountId,
) -> (Option<i64>, Option<String>, Option<i64>) {
    let read = shared.state.store().read(|db| {
        Ok(db
            .query_row(
                "SELECT fetched_at, failure, failure_since FROM tracker_sources WHERE source = ?1",
                params![format!("linear:{account}")],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?)
    });
    read.ok().flatten().unwrap_or((None, None, None))
}

/// Records how `account`'s unstarted sync went: answered now, or failed
/// with `failure` (JSON).
pub(super) fn put_source(
    shared: &Shared,
    account: LinearAccountId,
    failure: Option<&str>,
) -> Result<(), StoreError> {
    let now = super::now_ms();
    shared.state.store().local(|sql| {
        let source = format!("linear:{account}");
        match failure {
            None => sql.execute(
                "INSERT INTO tracker_sources (source, fetched_at, failure, failure_since) \
                 VALUES (?1, ?2, NULL, NULL) ON CONFLICT(source) DO UPDATE SET \
                 fetched_at = excluded.fetched_at, failure = NULL, failure_since = NULL",
                params![source, now],
            )?,
            Some(failure) => sql.execute(
                "INSERT INTO tracker_sources (source, fetched_at, failure, failure_since) \
                 VALUES (?1, NULL, ?2, ?3) ON CONFLICT(source) DO UPDATE SET \
                 failure = excluded.failure, \
                 failure_since = coalesce(tracker_sources.failure_since, excluded.failure_since)",
                params![source, failure, now],
            )?,
        };
        Ok(())
    })
}

/// The project a row `found` reads with this `id` and `name` is in; `None`
/// when it has neither.
fn project_ref(id: Option<String>, name: Option<String>) -> Option<ProjectRef> {
    (id.is_some() || name.is_some()).then_some(ProjectRef { id, name })
}

/// The Linear project the cached `issue` of `organization` in `shared` is in;
/// `None` when it is in none or isn't cached. An account that has cached the
/// project's id goes before one that hasn't.
pub(super) fn project_of(
    shared: &Shared,
    organization: &LinearOrganizationId,
    issue: &LinearIssueId,
) -> Option<LinearProjectRef> {
    let read = shared.state.store().read(|db| {
        Ok(db
            .query_row(
                "SELECT i.project_id, i.project_name FROM linear_issues i \
                 JOIN linear_accounts a ON a.id = i.account \
                 WHERE a.organization_id = ?1 AND i.id = ?2 \
                 ORDER BY i.project_id IS NULL LIMIT 1",
                params![organization.as_str(), issue.as_str()],
                |row| Ok(project_ref(row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .flatten()
            .map(super::project_ref))
    });
    read.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read an issue's project in the Linear cache");
        None
    })
}

/// The state of a row `found` reads: its id, its name, then its type.
fn state_ref(row: &SqlRow<'_>) -> rusqlite::Result<ensemblr_linear::model::StateRef> {
    Ok(ensemblr_linear::model::StateRef {
        id: row.get(5)?,
        name: row.get(14)?,
        kind: row.get(6)?,
    })
}

/// `account`'s cached rows, of `team` if one, as Linear's own rows: the
/// control port's list. Applies the Window cap before filtering by team.
/// A row cached before names were kept has its type for its name.
///
/// # Errors
///
/// The store or a row couldn't be read.
pub(super) fn found(
    shared: &Shared,
    account: LinearAccountId,
    team: Option<&str>,
) -> Result<Vec<Issue>, StoreError> {
    use ensemblr_linear::model::{TeamKey, User};
    shared.state.store().read(|db| {
        let mut statement = db.prepare(
            "SELECT id, identifier, team_id, team_key, title, state_id, state_type, priority, \
             assignee_id, assignee_name, project_name, url, branch_name, updated_at, \
             coalesce(nullif(state_name, ''), state_type), project_id \
             FROM (SELECT * FROM linear_issues WHERE account = ?1 AND scopes & ?3 != 0 \
                   ORDER BY updated_at DESC, id LIMIT ?4) \
             WHERE (?2 IS NULL OR team_id = ?2) ORDER BY updated_at DESC, id",
        )?;
        let rows = statement.query_map(
            params![
                account.to_string(),
                team,
                SCOPE_WINDOW,
                super::sync::WINDOW_CAP
            ],
            |row| {
                Ok(Issue {
                    id: row.get(0)?,
                    identifier: row.get(1)?,
                    team: TeamKey {
                        id: row.get(2)?,
                        key: row.get(3)?,
                    },
                    title: row.get(4)?,
                    state: state_ref(row)?,
                    priority: f64::from(u8::try_from(row.get::<_, i64>(7)?).unwrap_or(0)),
                    assignee: row
                        .get::<_, Option<String>>(8)?
                        .map(|id| -> rusqlite::Result<User> {
                            Ok(User {
                                name: row
                                    .get::<_, Option<String>>(9)?
                                    .unwrap_or_else(|| id.clone()),
                                id,
                            })
                        })
                        .transpose()?,
                    project: project_ref(row.get(15)?, row.get(10)?),
                    url: row.get(11)?,
                    branch_name: row.get(12)?,
                    updated_at: row.get(13)?,
                    description: None,
                    cycle: None,
                    parent: None,
                    comments: None,
                    archived_at: None,
                    trashed: None,
                })
            },
        )?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
}
