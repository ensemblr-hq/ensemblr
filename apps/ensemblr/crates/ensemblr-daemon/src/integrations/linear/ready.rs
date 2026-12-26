//! Linear's part of issue pickup (ADR 0275): the open issues in the ready
//! status of the teams a Project claims, read from every connected account.
//! Which teams and Linear projects the claims name is settled over all
//! accounts before any issue is read, so a name two organizations share
//! starts none of theirs.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ensemblr_core::integrations::{
    IssueSource, LinearAccountId, LinearIssueId, LinearIssueRef, LinearOrganizationId, LinearTeamId,
};
use ensemblr_core::{Source, Tracker};
use ensemblr_linear::model::{Issue, IssuesPage, Nodes, ReadyProjects, ReadyTeams};
use ensemblr_linear::queries::{self, Operation};
use ensemblr_protocol::{PickupNotice, SourceProblem};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use uuid::Uuid;

use super::problem::Problem;
use super::{accounts, call};
use crate::integrations::trackers::ready::{Ask, MOST, Ready, ReadyIssue, notice};
use crate::shared::Shared;

/// A team or a Linear project one account sees.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Container {
    /// Linear's id of it.
    id: String,
    /// What a claim may name it by: a team's key or a Linear project's name.
    text: String,
}

/// The claimed containers one account sees.
struct Seen {
    /// The account.
    account: LinearAccountId,
    /// Its organization.
    organization: LinearOrganizationId,
    /// Its teams.
    teams: Vec<Container>,
    /// Its Linear projects, none when the Project claims none.
    projects: Vec<Container>,
}

/// The ready issues of the teams `ask` claims, from every account, at most
/// [`MOST`] of them. One account that can't be read starts none, since a name
/// could stand for something it didn't answer for.
pub(super) async fn ready(shared: &Arc<Shared>, ask: &Ask<'_>) -> Ready {
    let rows = match accounts::try_all(shared) {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!(%error, "couldn't read the Linear accounts");
            return unread(Problem::Unreachable);
        }
    };
    let claims = &ask.scope.linear_teams;
    if rows.is_empty() || claims.is_empty() {
        let connected = !rows.is_empty();
        return Ready::unasked(notice(IssueSource::Linear, connected, !claims.is_empty()));
    }
    found(shared, rows, ask).await.unwrap_or_else(unread)
}

/// The answer of a Linear that couldn't be read.
fn unread(problem: Problem) -> Ready {
    Ready::unasked(Some(PickupNotice::Unread {
        tracker: IssueSource::Linear,
        problem: SourceProblem::Linear {
            linear: problem.linear(),
        },
    }))
}

/// The ready issues `ask` finds on the accounts `rows`.
///
/// # Errors
///
/// The [`Problem`] of the request that failed.
async fn found(
    shared: &Arc<Shared>,
    rows: Vec<accounts::Row>,
    ask: &Ask<'_>,
) -> Result<Ready, Problem> {
    let (claimed_teams, claimed_projects) = (&ask.scope.linear_teams, &ask.scope.linear_projects);
    let mut accounts = Vec::new();
    for row in rows {
        let seen = see(shared, row, claimed_teams, claimed_projects).await?;
        if !seen.teams.is_empty() {
            accounts.push(seen);
        }
    }
    let (teams, mut doubled) = resolve(claimed_teams, &accounts, |seen| &seen.teams);
    let (projects, doubled_projects) = resolve(claimed_projects, &accounts, |seen| &seen.projects);
    doubled.extend(doubled_projects);

    let tracker = IssueSource::Linear;
    let mut ready = Ready {
        issues: Vec::new(),
        notices: doubled
            .into_iter()
            .map(|key| PickupNotice::Ambiguous { tracker, key })
            .collect(),
    };
    let mut cut = false;
    for seen in accounts {
        let taken = |all: &[Container], taken: &BTreeSet<String>| -> Vec<String> {
            let ids = all.iter().map(|container| container.id.clone());
            ids.filter(|id| taken.contains(id)).collect()
        };
        let teams = taken(&seen.teams, &teams);
        let projects = (!claimed_projects.is_empty()).then(|| taken(&seen.projects, &projects));
        if teams.is_empty() || projects.as_ref().is_some_and(Vec::is_empty) {
            continue;
        }
        let filter = filter(ask.marker, &teams, projects.as_deref());
        let left = MOST - ready.issues.len();
        let (issues, more) = issues(shared, seen.account, &filter, left).await?;
        cut |= more;
        let organization = seen.organization;
        ready.issues.extend(
            issues
                .into_iter()
                .map(|issue| ready_issue(organization.clone(), issue)),
        );
    }
    if cut {
        ready.notices.push(PickupNotice::Truncated { tracker });
    }
    Ok(ready)
}

/// What the account `row` sees of the claimed `teams` and `projects`.
///
/// # Errors
///
/// The [`Problem`] of the request that failed.
async fn see(
    shared: &Arc<Shared>,
    row: accounts::Row,
    teams: &[String],
    projects: &[String],
) -> Result<Seen, Problem> {
    let teams = every(
        shared,
        row.id,
        queries::READY_TEAMS,
        &any_of(teams, "key"),
        |page: ReadyTeams| page.teams,
    )
    .await?
    .into_iter()
    .map(|team| Container {
        id: team.id,
        text: team.key,
    })
    .collect();
    let projects = if projects.is_empty() {
        Vec::new()
    } else {
        every(
            shared,
            row.id,
            queries::READY_PROJECTS,
            &any_of(projects, "name"),
            |page: ReadyProjects| page.projects,
        )
        .await?
        .into_iter()
        .map(|project| Container {
            id: project.id,
            text: project.name,
        })
        .collect()
    };
    Ok(Seen {
        account: row.id,
        organization: row.organization,
        teams,
        projects,
    })
}

/// Every node of `operation`'s list as `account` sees it under
/// `filter`; `nodes` takes the list out of an answer.
///
/// # Errors
///
/// The [`Problem`] of the request that failed.
async fn every<Answer: DeserializeOwned, Node>(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    operation: Operation,
    filter: &Value,
    nodes: fn(Answer) -> Nodes<Node>,
) -> Result<Vec<Node>, Problem> {
    let _credentials = accounts::credentials(shared, account).read_owned().await;
    let mut all = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let variables = json!({"filter": filter, "after": after});
        let page = nodes(call::run(shared, account, operation, variables).await?);
        all.extend(page.nodes);
        after = page
            .page_info
            .filter(|info| info.has_next_page)
            .and_then(|info| info.end_cursor);
        if after.is_none() {
            return Ok(all);
        }
    }
}

/// The issues `filter` keeps on `account`, the oldest update first, at
/// most `most`, and whether there are more.
///
/// # Errors
///
/// The [`Problem`] of the request that failed.
async fn issues(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    filter: &Value,
    most: usize,
) -> Result<(Vec<Issue>, bool), Problem> {
    let _credentials = accounts::credentials(shared, account).read_owned().await;
    let mut issues = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let variables = json!({"filter": filter, "after": after});
        let page: IssuesPage = call::run(shared, account, queries::READY_ISSUES, variables).await?;
        issues.extend(page.issues.nodes);
        let info = page.issues.page_info;
        after = info.end_cursor.filter(|_| info.has_next_page);
        if issues.len() > most || (issues.len() == most && after.is_some()) {
            issues.truncate(most);
            return Ok((issues, true));
        }
        if after.is_none() {
            return Ok((issues, false));
        }
    }
}

/// The `or` filter of `claims`: a claim that is a UUID names an id, any other
/// the field `field`, without regard to case.
fn any_of(claims: &[String], field: &str) -> Value {
    let (ids, names): (Vec<&String>, Vec<&String>) = claims
        .iter()
        .partition(|claim| Uuid::parse_str(claim).is_ok());
    let ids = (!ids.is_empty()).then(|| json!({"id": {"in": ids}}));
    let by_text = names
        .into_iter()
        .map(|name| json!({field: {"eqIgnoreCase": name}}));
    json!({"or": ids.into_iter().chain(by_text).collect::<Vec<_>>()})
}

/// The issue filter: the status `marker` names, in any open workflow type, in
/// the teams with the ids `teams` and, when the Project claims any, in the
/// Linear projects with the ids `projects`.
fn filter(marker: &str, teams: &[String], projects: Option<&[String]>) -> Value {
    let state = json!({
        "name": {"eqIgnoreCase": marker.trim()},
        "type": {"nin": ["completed", "canceled"]},
    });
    let team = json!({"id": {"in": teams}});
    match projects {
        Some(projects) => {
            json!({"state": state, "team": team, "project": {"id": {"in": projects}}})
        }
        None => json!({"state": state, "team": team}),
    }
}

/// The ids `claims` take of the containers `of` gives for each of `accounts`:
/// one a claim names by id, and all a claim names by text, unless that text
/// names some of more than one organization and not all of them are claimed by
/// id too. With them, the claims skipped for that.
fn resolve<'a>(
    claims: &[String],
    accounts: &'a [Seen],
    of: fn(&'a Seen) -> &'a Vec<Container>,
) -> (BTreeSet<String>, Vec<String>) {
    let mut taken = BTreeSet::new();
    let mut doubled = Vec::new();
    for claim in claims {
        let text = claim.to_lowercase();
        let mut named: BTreeMap<&str, &LinearOrganizationId> = BTreeMap::new();
        for seen in accounts {
            for container in of(seen) {
                if container.id == *claim {
                    taken.insert(claim.clone());
                } else if container.text.to_lowercase() == text {
                    named.insert(&container.id, &seen.organization);
                }
            }
        }
        let organizations: BTreeSet<&str> = named.values().map(|id| id.as_str()).collect();
        let pinned = named
            .keys()
            .all(|id| claims.iter().any(|claim| claim == id));
        if organizations.len() > 1 && !pinned {
            doubled.push(claim.clone());
        } else {
            taken.extend(named.into_keys().map(str::to_owned));
        }
    }
    (taken, doubled)
}

/// `issue` of `organization` as a ready issue.
fn ready_issue(organization: LinearOrganizationId, issue: Issue) -> ReadyIssue {
    let reference = LinearIssueRef {
        organization,
        issue: LinearIssueId::new(issue.id),
        identifier: issue.identifier.clone(),
        team: LinearTeamId::new(issue.team.id),
    };
    ReadyIssue {
        priority: super::cache::priority(issue.priority),
        identifier: issue.identifier,
        updated_at: issue.updated_at,
        source: Source::Issue {
            title: issue.title,
            url: issue.url,
            tracker: Tracker::Linear(Box::new(reference)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An account of `organization` that sees `teams`, each an id and a key.
    fn seen(organization: &str, teams: &[(&str, &str)]) -> Seen {
        Seen {
            account: LinearAccountId::from_uuid(Uuid::nil()),
            organization: LinearOrganizationId::new(organization),
            teams: teams
                .iter()
                .map(|(id, key)| Container {
                    id: (*id).to_owned(),
                    text: (*key).to_owned(),
                })
                .collect(),
            projects: Vec::new(),
        }
    }

    /// The team ids `claims` take of `accounts`, and the claims skipped.
    fn teams(claims: &[&str], accounts: &[Seen]) -> (Vec<String>, Vec<String>) {
        let claims: Vec<String> = claims.iter().map(|claim| (*claim).to_owned()).collect();
        let (taken, doubled) = resolve(&claims, accounts, |seen| &seen.teams);
        (taken.into_iter().collect(), doubled)
    }

    #[test]
    fn a_claim_is_an_id_when_it_is_a_uuid_and_a_name_otherwise() {
        let id = "8b0c4a0e-3f61-4a7a-9d0c-0f4a2b7b5e11";
        let claims = vec![id.to_owned(), "ENG".to_owned()];
        assert_eq!(
            any_of(&claims, "key"),
            json!({"or": [{"id": {"in": [id]}}, {"key": {"eqIgnoreCase": "ENG"}}]})
        );
        let (team, project) = (["a".to_owned()], ["p".to_owned()]);
        let state =
            json!({"name": {"eqIgnoreCase": "Ready"}, "type": {"nin": ["completed", "canceled"]}});
        assert_eq!(
            filter(" Ready ", &team, None),
            json!({"state": state, "team": {"id": {"in": ["a"]}}})
        );
        assert_eq!(
            filter("Ready", &team, Some(&project)),
            json!({"state": state, "team": {"id": {"in": ["a"]}}, "project": {"id": {"in": ["p"]}}})
        );
    }

    #[test]
    fn a_key_of_two_organizations_is_skipped_unless_both_teams_are_claimed_by_id() {
        let two = [seen("one", &[("a", "ENG")]), seen("two", &[("b", "eng")])];
        assert_eq!(teams(&["ENG"], &two), (vec![], vec!["ENG".to_owned()]));
        assert_eq!(
            teams(&["ENG", "a"], &two),
            (vec!["a".to_owned()], vec!["ENG".to_owned()])
        );
        let both = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(teams(&["ENG", "a", "b"], &two), (both, vec![]));

        let same = [seen("one", &[("a", "ENG")]), seen("one", &[("a", "ENG")])];
        assert_eq!(teams(&["ENG"], &same), (vec!["a".to_owned()], vec![]));
    }
}
