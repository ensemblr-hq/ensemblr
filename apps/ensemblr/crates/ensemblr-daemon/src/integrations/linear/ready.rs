//! Linear's part of issue pickup (ADR 0275): the open issues in the ready
//! status of the teams a Project claims, read from every connected account.

use std::collections::BTreeSet;
use std::sync::Arc;

use ensemblr_core::integrations::{
    IssueSource, LinearIssueId, LinearIssueRef, LinearOrganizationId, LinearTeamId,
};
use ensemblr_core::{Source, Tracker};
use ensemblr_linear::model::{Issue, ReadyIssues, TeamKey};
use ensemblr_linear::queries;
use ensemblr_protocol::{PickupNotice, SourceProblem};
use serde_json::{Value, json};
use uuid::Uuid;

use super::problem::Problem;
use super::{accounts, call};
use crate::integrations::trackers::ready::{Ask, MOST, Ready, ReadyIssue, notice};
use crate::shared::Shared;

/// What one account answered.
struct Read {
    /// The account's organization.
    organization: LinearOrganizationId,
    /// The claimed teams it sees.
    teams: Vec<TeamKey>,
    /// Its ready issues.
    issues: Vec<Issue>,
    /// It had more than [`MOST`].
    cut: bool,
}

/// The ready issues of the teams `ask` claims, from every account. One
/// account that can't be read starts none of them, since a team key could name
/// a team it didn't answer for.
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
    let teams = any_of(claims, "key");
    let filter = filter(ask.marker, &teams, &ask.scope.linear_projects);
    let mut reads = Vec::new();
    for row in rows {
        match read(shared, &row, &teams, &filter).await {
            Ok(read) => reads.push(read),
            Err(problem) => return unread(problem),
        }
    }
    found(claims, reads)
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

/// Reads every page of `row`'s ready issues under its credential gate.
///
/// # Errors
///
/// The [`Problem`] of the request that failed.
async fn read(
    shared: &Arc<Shared>,
    row: &accounts::Row,
    teams: &Value,
    filter: &Value,
) -> Result<Read, Problem> {
    let _credentials = accounts::credentials(shared, row.id).read_owned().await;
    let mut read = Read {
        organization: row.organization.clone(),
        teams: Vec::new(),
        issues: Vec::new(),
        cut: false,
    };
    let mut after: Option<String> = None;
    loop {
        let variables = json!({"teams": teams, "filter": filter, "after": after});
        let page: ReadyIssues = call::run(shared, row.id, queries::READY_ISSUES, variables).await?;
        read.teams = page.teams.nodes;
        read.issues.extend(page.issues.nodes);
        after = page.issues.page_info.end_cursor;
        if !page.issues.page_info.has_next_page || after.is_none() {
            break;
        }
        if read.issues.len() >= MOST {
            read.cut = true;
            break;
        }
    }
    read.issues.truncate(MOST);
    Ok(read)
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
/// `teams` and, when the Project names any, in `projects`.
fn filter(marker: &str, teams: &Value, projects: &[String]) -> Value {
    let state = json!({
        "name": {"eqIgnoreCase": marker.trim()},
        "type": {"nin": ["completed", "canceled"]},
    });
    if projects.is_empty() {
        json!({"state": state, "team": teams})
    } else {
        json!({"state": state, "team": teams, "project": any_of(projects, "name")})
    }
}

/// The team keys among `claims` that name teams of more than one organization
/// in `reads`, and whose teams aren't all claimed by id too.
fn ambiguous<'a>(claims: &'a [String], reads: &[Read]) -> Vec<&'a String> {
    claims
        .iter()
        .filter(|claim| {
            let named = reads.iter().flat_map(|read| {
                read.teams
                    .iter()
                    .filter(|team| team.key.eq_ignore_ascii_case(claim))
                    .map(move |team| (&read.organization, &team.id))
            });
            let mut organizations = BTreeSet::new();
            let mut unpinned = false;
            for (organization, id) in named {
                organizations.insert(organization.to_string());
                unpinned |= !claims.contains(id);
            }
            unpinned && organizations.len() > 1
        })
        .collect()
}

/// What `reads` found for `claims`: the issues of every team a claim names by
/// id, or by a key that names one organization.
fn found(claims: &[String], reads: Vec<Read>) -> Ready {
    let doubled = ambiguous(claims, &reads);
    let takes = |team: &TeamKey| {
        claims.iter().any(|claim| {
            *claim == team.id
                || (claim.eq_ignore_ascii_case(&team.key) && !doubled.contains(&claim))
        })
    };
    let tracker = IssueSource::Linear;
    let mut notices: Vec<PickupNotice> = doubled
        .iter()
        .map(|key| PickupNotice::Ambiguous {
            tracker,
            key: (*key).clone(),
        })
        .collect();
    if reads.iter().any(|read| read.cut) {
        notices.push(PickupNotice::Truncated { tracker });
    }
    let issues = reads
        .into_iter()
        .flat_map(|read| {
            let organization = read.organization;
            read.issues
                .into_iter()
                .map(move |issue| (organization.clone(), issue))
        })
        .filter(|(_, issue)| takes(&issue.team))
        .map(|(organization, issue)| ready_issue(organization, issue))
        .collect();
    Ready { issues, notices }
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

    /// A claimed team `id` with key `key`.
    fn team(id: &str, key: &str) -> TeamKey {
        TeamKey {
            id: id.to_owned(),
            key: key.to_owned(),
        }
    }

    /// An account of `organization` that sees `teams`.
    fn answered(organization: &str, teams: Vec<TeamKey>) -> Read {
        Read {
            organization: LinearOrganizationId::new(organization),
            teams,
            issues: Vec::new(),
            cut: false,
        }
    }

    #[test]
    fn a_claim_is_an_id_when_it_is_a_uuid_and_a_name_otherwise() {
        let id = "8b0c4a0e-3f61-4a7a-9d0c-0f4a2b7b5e11";
        let claims = vec![id.to_owned(), "ENG".to_owned()];
        let teams = any_of(&claims, "key");
        assert_eq!(
            teams,
            json!({"or": [{"id": {"in": [id]}}, {"key": {"eqIgnoreCase": "ENG"}}]})
        );
        assert_eq!(
            filter(" Ready ", &teams, &[]),
            json!({
                "state": {"name": {"eqIgnoreCase": "Ready"}, "type": {"nin": ["completed", "canceled"]}},
                "team": teams,
            })
        );
        assert_eq!(
            filter("Ready", &teams, &["Website".to_owned()]).get("project"),
            Some(&json!({"or": [{"name": {"eqIgnoreCase": "Website"}}]}))
        );
    }

    #[test]
    fn a_key_of_two_organizations_is_ambiguous_unless_both_teams_are_claimed_by_id() {
        let reads = [
            answered("one", vec![team("a", "ENG")]),
            answered("two", vec![team("b", "eng")]),
        ];
        let key = vec!["ENG".to_owned()];
        assert_eq!(ambiguous(&key, &reads), [&key[0]]);

        let pinned = vec!["ENG".to_owned(), "a".to_owned(), "b".to_owned()];
        assert_eq!(ambiguous(&pinned, &reads), Vec::<&String>::new());

        let same = [
            answered("one", vec![team("a", "ENG")]),
            answered("one", vec![team("a", "ENG")]),
        ];
        assert_eq!(ambiguous(&key, &same), Vec::<&String>::new());
    }
}
