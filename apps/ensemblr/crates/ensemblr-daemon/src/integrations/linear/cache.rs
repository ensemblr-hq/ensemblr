//! `linear_issues`, `linear_metadata` and the `linear:<account>` rows of
//! `tracker_sources`: the cache every read merges from. A row's `scopes`
//! is the mask of the syncs that saw it; one whose mask reaches 0 goes.

use std::collections::HashSet;

use ensemblr_core::integrations::{
    IssueState, LinearAccountId, LinearIssueId, LinearTeamId, Person, TeamRef, TrackerIssue,
    TrackerKey,
};
use ensemblr_linear::model::{Issue, Metadata};
use rusqlite::{OptionalExtension as _, Row as SqlRow, Transaction, params};

use super::accounts::Row as Account;
use crate::integrations::local::{SCOPE_SEARCH, SCOPE_STARTED, SCOPE_UNSTARTED, SCOPE_WINDOW};
use crate::shared::Shared;
use crate::store::StoreError;

/// The scopes an own write keeps; the state's own is set again.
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

/// Writes `issues` of `account` into the cache with `bits` added to each;
/// with `own`, an own write's, the state's scope is set again. Whether a
/// row is new or changed.
pub(super) fn upsert(
    shared: &Shared,
    account: LinearAccountId,
    issues: &[Issue],
    bits: i64,
    own: bool,
) -> Result<bool, StoreError> {
    let mut changed = false;
    shared.state.store().local(|sql| {
        for issue in issues {
            changed |= upsert_one(sql, account, issue, bits, own)?;
        }
        Ok(())
    })?;
    Ok(changed)
}

fn upsert_one(
    sql: &Transaction<'_>,
    account: LinearAccountId,
    issue: &Issue,
    bits: i64,
    own: bool,
) -> Result<bool, StoreError> {
    let account = account.to_string();
    let held: Option<(String, String, i64, String, String)> = sql
        .query_row(
            "SELECT updated_at, state_id, scopes, title, state_name FROM linear_issues \
             WHERE account = ?1 AND id = ?2",
            params![account, issue.id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    let before = held.as_ref().map_or(0, |held| held.2);
    let scopes = if own {
        (before & KEPT) | scope_of(&issue.state.kind) | bits
    } else {
        before | bits
    };
    if scopes == 0 {
        sql.execute(
            "DELETE FROM linear_issues WHERE account = ?1 AND id = ?2",
            params![account, issue.id],
        )?;
        return Ok(held.is_some());
    }
    let detail = issue
        .description
        .is_some()
        .then(|| serde_json::to_string(issue).unwrap_or_default());
    sql.execute(
        "INSERT INTO linear_issues (account, id, identifier, team_id, team_key, title, state_id, \
         state_type, priority, assignee_id, assignee_name, project_name, url, branch_name, \
         updated_at, scopes, detail_json, detail_fetched_at, state_name) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, \
         ?19) \
         ON CONFLICT(account, id) DO UPDATE SET identifier = excluded.identifier, \
         team_id = excluded.team_id, team_key = excluded.team_key, title = excluded.title, \
         state_id = excluded.state_id, state_type = excluded.state_type, \
         state_name = excluded.state_name, \
         priority = excluded.priority, assignee_id = excluded.assignee_id, \
         assignee_name = excluded.assignee_name, project_name = excluded.project_name, \
         url = excluded.url, branch_name = excluded.branch_name, updated_at = excluded.updated_at, \
         scopes = excluded.scopes, \
         detail_json = coalesce(excluded.detail_json, detail_json), \
         detail_fetched_at = coalesce(excluded.detail_fetched_at, detail_fetched_at)",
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
            detail,
            detail.as_ref().map(|_| super::now_ms()),
            issue.state.name,
        ],
    )?;
    Ok(held.is_none_or(|(updated, state, mask, title, name)| {
        updated != issue.updated_at
            || state != issue.state.id
            || mask != scopes
            || title != issue.title
            || name != issue.state.name
    }))
}

/// Clears `bit` on `account`'s rows that a complete sync didn't see, and
/// drops the rows left with no scope. Whether any went or changed.
pub(super) fn prune(
    shared: &Shared,
    account: LinearAccountId,
    bit: i64,
    seen: &HashSet<String>,
) -> Result<bool, StoreError> {
    let account = account.to_string();
    let mut changed = false;
    shared.state.store().local(|sql| {
        let held: Vec<String> = {
            let mut statement = sql
                .prepare("SELECT id FROM linear_issues WHERE account = ?1 AND scopes & ?2 != 0")?;
            let ids = statement.query_map(params![account, bit], |row| row.get(0))?;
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

/// The rows of `accounts` with `bit` (any scope for 0), of `team` if one,
/// most recently updated first.
pub(super) fn rows(
    shared: &Shared,
    accounts: &[Account],
    bit: i64,
    team: Option<&LinearTeamId>,
) -> Vec<TrackerIssue> {
    let mask = if bit == 0 { -1 } else { bit };
    let read = shared.state.store().read(|db| {
        let mut statement = db.prepare(
            "SELECT id, identifier, team_id, team_key, title, state_type, priority, assignee_id, \
             assignee_name, project_name, url, updated_at, state_name FROM linear_issues \
             WHERE account = ?1 AND scopes & ?2 != 0 AND (?3 IS NULL OR team_id = ?3) \
             ORDER BY updated_at DESC",
        )?;
        let mut found = Vec::new();
        for account in accounts {
            let rows = statement.query_map(
                params![account.id.to_string(), mask, team.map(LinearTeamId::as_str)],
                |row| tracker_issue(account, row),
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
    found.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    found
}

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
        team: Some(TeamRef {
            id: LinearTeamId::new(row.get::<_, String>(2)?),
            key: row.get(3)?,
        }),
        project_name: row.get(9)?,
        priority: u8::try_from(row.get::<_, i64>(6)?).unwrap_or(0),
        state: IssueState::of_linear(&state).unwrap_or(IssueState::Backlog),
        state_name: row.get(12)?,
        assignee,
        organization_name: Some(account.organization_name.clone()),
        account: Some(account.id),
        takers: Vec::new(),
        updated_at: row.get(11)?,
    })
}

/// The accounts among `accounts` whose cache holds `issue` (an id or an
/// identifier), with its id.
pub(super) fn holders(
    shared: &Shared,
    accounts: &[Account],
    issue: &str,
) -> Vec<(LinearAccountId, String)> {
    let read = shared.state.store().read(|db| {
        let mut statement = db.prepare(
            "SELECT id FROM linear_issues WHERE account = ?1 AND (id = ?2 OR identifier = ?2)",
        )?;
        let mut found = Vec::new();
        for account in accounts {
            let id: Option<String> = statement
                .query_row(params![account.id.to_string(), issue], |row| row.get(0))
                .optional()?;
            if let Some(id) = id {
                found.push((account.id, id));
            }
        }
        Ok(found)
    });
    read.unwrap_or_default()
}

/// Replaces `account`'s search hits with `issues`.
pub(super) fn replace_search(
    shared: &Shared,
    account: LinearAccountId,
    issues: &[Issue],
) -> Result<bool, StoreError> {
    let mut changed = false;
    shared.state.store().local(|sql| {
        let account_text = account.to_string();
        sql.execute(
            "UPDATE linear_issues SET scopes = scopes & ~?2 WHERE account = ?1",
            params![account_text, SCOPE_SEARCH],
        )?;
        sql.execute(
            "DELETE FROM linear_issues WHERE account = ?1 AND scopes = 0",
            params![account_text],
        )?;
        for issue in issues {
            changed |= upsert_one(sql, account, issue, SCOPE_SEARCH, false)?;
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
/// how it last failed (a `LinearProblem` as JSON) and since when.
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

/// The state of a row `found` reads: its id, its name, then its type.
fn state_ref(row: &SqlRow<'_>) -> rusqlite::Result<ensemblr_linear::model::StateRef> {
    Ok(ensemblr_linear::model::StateRef {
        id: row.get(5)?,
        name: row.get(14)?,
        kind: row.get(6)?,
    })
}

/// `account`'s cached rows, of `team` if one, as Linear's own rows: the
/// control port's list. A row cached before names were kept has its type
/// for its name.
pub(super) fn found(shared: &Shared, account: LinearAccountId, team: Option<&str>) -> Vec<Issue> {
    use ensemblr_linear::model::{NameOnly, TeamKey, User};
    let read = shared.state.store().read(|db| {
        let mut statement = db.prepare(
            "SELECT id, identifier, team_id, team_key, title, state_id, state_type, priority, \
             assignee_id, assignee_name, project_name, url, branch_name, updated_at, \
             coalesce(nullif(state_name, ''), state_type) \
             FROM linear_issues WHERE account = ?1 AND (?2 IS NULL OR team_id = ?2) \
             ORDER BY updated_at DESC",
        )?;
        let rows = statement.query_map(params![account.to_string(), team], |row| {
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
                project: row
                    .get::<_, Option<String>>(10)?
                    .map(|name| NameOnly { name: Some(name) }),
                url: row.get(11)?,
                branch_name: row.get(12)?,
                updated_at: row.get(13)?,
                description: None,
                cycle: None,
                comments: None,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    });
    read.unwrap_or_default()
}
