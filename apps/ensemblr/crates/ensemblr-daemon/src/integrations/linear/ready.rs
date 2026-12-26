//! Linear's part of issue pickup (ADR 0275): the open issues in the ready
//! status that a Project's Issue links take, read from every connected account.
//! Which teams and Linear projects the links name is settled over all
//! accounts before any issue is read, so a name two organizations share
//! starts none of theirs.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ensemblr_core::integrations::{
    IssueLink, IssueSource, LinearAccountId, LinearIssueId, LinearIssueRef, LinearOrganizationId,
    LinearTeamId, LinkKind, TeamRef, links_name, names_team, teams_named,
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
    /// What a link may name it by: a team's key or a Linear project's name.
    text: String,
}

/// What the links name, each once: a link's own team or project, and the teams
/// it is narrowed to.
struct Named {
    /// Teams, by key or id.
    teams: Vec<String>,
    /// Linear projects, by name or id.
    projects: Vec<String>,
}

impl Named {
    /// What `links` name.
    fn of(links: &[IssueLink]) -> Self {
        let projects = links.iter().filter(|link| link.kind == LinkKind::Project);
        Self {
            teams: teams_named(links).into_iter().map(str::to_owned).collect(),
            projects: once(projects.map(|link| link.id.clone())),
        }
    }
}

/// `texts` in their order, each once.
fn once(texts: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    texts.filter(|text| seen.insert(text.clone())).collect()
}

/// The linked containers one account sees.
struct Seen {
    /// The account.
    account: LinearAccountId,
    /// Its organization.
    organization: LinearOrganizationId,
    /// Its teams.
    teams: Vec<Container>,
    /// Its Linear projects, none when no link names one.
    projects: Vec<Container>,
}

/// The ready issues `ask`'s links take, from every account, at most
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
    let links = ask.links.linear.as_deref();
    let (false, Some(named @ [_, ..])) = (rows.is_empty(), links) else {
        return Ready::unasked(notice(IssueSource::Linear, !rows.is_empty(), links));
    };
    found(shared, rows, named, ask.marker)
        .await
        .unwrap_or_else(unread)
}

/// Whether one of the Linear issues `held` is still open in the status
/// `marker`. It asks for them by Linear's own ids, in whatever team or project
/// they are by now. An issue of an organization with no account here counts as
/// yes, and so does every one when Linear can't be read.
pub(super) async fn still_ready(shared: &Arc<Shared>, held: &[Tracker], marker: &str) -> bool {
    let mut issues: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for tracker in held {
        if let Tracker::Linear(issue) = tracker {
            let of_organization = issues.entry(issue.organization.as_str()).or_default();
            of_organization.push(issue.issue.as_str());
        }
    }
    if issues.is_empty() {
        return false;
    }
    let Ok(rows) = accounts::try_all(shared).inspect_err(
        |error| tracing::warn!(%error, "couldn't read the Linear accounts to ask about an issue"),
    ) else {
        return true;
    };
    for (organization, ids) in issues {
        let filter = filter(marker, &[json!({"id": {"in": ids}})]);
        let accounts: Vec<LinearAccountId> = rows
            .iter()
            .filter(|row| row.organization.as_str() == organization)
            .map(|row| row.id)
            .collect();
        if accounts.is_empty() {
            return true;
        }
        for account in accounts {
            let found = self::issues(shared, account, &filter, MOST).await;
            if !found.is_ok_and(|(found, _)| found.is_empty()) {
                return true;
            }
        }
    }
    false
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

/// The issues in the status `marker` that `links` take on the accounts `rows`.
///
/// # Errors
///
/// The [`Problem`] of the request that failed.
async fn found(
    shared: &Arc<Shared>,
    rows: Vec<accounts::Row>,
    links: &[IssueLink],
    marker: &str,
) -> Result<Ready, Problem> {
    let wanted = Named::of(links);
    let mut accounts = Vec::new();
    for row in rows {
        accounts.push(see(shared, row, &wanted).await?);
    }
    let (teams, mut doubled) = resolve(&wanted.teams, &accounts, |seen| &seen.teams);
    let (projects, doubled_projects) = resolve(&wanted.projects, &accounts, |seen| &seen.projects);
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
        let any = terms(links, &seen, &teams, &projects);
        if any.is_empty() {
            continue;
        }
        let left = MOST - ready.issues.len();
        let filter = filter(marker, &any);
        let (issues, more) = issues(shared, seen.account, &filter, left).await?;
        cut |= more;
        let organization = seen.organization;
        ready.issues.extend(
            issues
                .into_iter()
                .filter(|issue| taken(links, issue))
                .map(|issue| ready_issue(organization.clone(), issue)),
        );
    }
    if cut {
        ready.notices.push(PickupNotice::Truncated { tracker });
    }
    Ok(ready)
}

/// Whether `links` take `issue`, by the rule the Backlog and New Workspace go by.
fn taken(links: &[IssueLink], issue: &Issue) -> bool {
    let team = TeamRef {
        id: LinearTeamId::new(issue.team.id.clone()),
        key: issue.team.key.clone(),
    };
    let project = issue.project.clone().map(super::project_ref);
    links_name(links, &team, project.as_ref())
}

/// The issue filter's terms for the account `seen`, one for each of `links` that
/// names something of it: its team, or its Linear project in the teams the link
/// is narrowed to. Only the `teams` and `projects` with these ids count.
fn terms(
    links: &[IssueLink],
    seen: &Seen,
    teams: &BTreeSet<String>,
    projects: &BTreeSet<String>,
) -> Vec<Value> {
    let team_ids = |named: &dyn Fn(&Container) -> bool| -> Vec<&str> {
        let all = seen.teams.iter().filter(|team| teams.contains(&team.id));
        all.filter(|team| named(team))
            .map(|team| team.id.as_str())
            .collect()
    };
    let term = |link: &IssueLink| {
        if link.kind == LinkKind::Container {
            let ids = team_ids(&|team| link.names_container(&team.id, &team.text));
            return (!ids.is_empty()).then(|| json!({"team": {"id": {"in": ids}}}));
        }
        let ids: Vec<&str> = seen
            .projects
            .iter()
            .filter(|project| projects.contains(&project.id))
            .filter(|project| link.names_project(Some(&project.id), Some(&project.text)))
            .map(|project| project.id.as_str())
            .collect();
        if ids.is_empty() {
            return None;
        }
        let project = json!({"id": {"in": ids}});
        if link.teams.is_empty() {
            return Some(json!({ "project": project }));
        }
        let within = team_ids(&|team| {
            let mut named = link.teams.iter();
            named.any(|named| names_team(named, &team.id, &team.text))
        });
        (!within.is_empty()).then(|| json!({"project": project, "team": {"id": {"in": within}}}))
    };
    links.iter().filter_map(term).collect()
}

/// What the account `row` sees of what is `named`.
///
/// # Errors
///
/// The [`Problem`] of the request that failed.
async fn see(shared: &Arc<Shared>, row: accounts::Row, named: &Named) -> Result<Seen, Problem> {
    let teams = if named.teams.is_empty() {
        Vec::new()
    } else {
        let filter = any_of(&named.teams, "key");
        let teams = |page: ReadyTeams| page.teams;
        every(shared, row.id, queries::READY_TEAMS, &filter, teams).await?
    };
    let projects = if named.projects.is_empty() {
        Vec::new()
    } else {
        let filter = any_of(&named.projects, "name");
        let projects = |page: ReadyProjects| page.projects;
        every(shared, row.id, queries::READY_PROJECTS, &filter, projects).await?
    };
    Ok(Seen {
        account: row.id,
        organization: row.organization,
        teams: teams
            .into_iter()
            .map(|team| Container {
                id: team.id,
                text: team.key,
            })
            .collect(),
        projects: projects
            .into_iter()
            .map(|project| Container {
                id: project.id,
                text: project.name,
            })
            .collect(),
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

/// The issue filter: the status `marker` names, in any open workflow type, and
/// any one of `terms`.
fn filter(marker: &str, terms: &[Value]) -> Value {
    let state = json!({
        "name": {"eqIgnoreCase": marker.trim()},
        "type": {"nin": ["completed", "canceled"]},
    });
    json!({"state": state, "or": terms})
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
    use ensemblr_core::integrations::linear_file_links;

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
        let state =
            json!({"name": {"eqIgnoreCase": "Ready"}, "type": {"nin": ["completed", "canceled"]}});
        let terms = [json!({"team": {"id": {"in": ["a"]}}})];
        assert_eq!(
            filter(" Ready ", &terms),
            json!({"state": state, "or": [{"team": {"id": {"in": ["a"]}}}]})
        );
    }

    #[test]
    fn a_link_asks_for_its_team_or_for_its_project_in_the_teams_it_is_narrowed_to() {
        let (web, api) = (("web-id", "WEB"), ("api-id", "API"));
        let account = Seen {
            projects: vec![Container {
                id: "site-id".to_owned(),
                text: "Site".to_owned(),
            }],
            ..seen("one", &[web, api])
        };
        let asked = |links: &[IssueLink]| {
            let named = Named::of(links);
            let accounts = std::slice::from_ref(&account);
            let (teams, _) = resolve(&named.teams, accounts, |seen| &seen.teams);
            let (projects, _) = resolve(&named.projects, accounts, |seen| &seen.projects);
            terms(links, &account, &teams, &projects)
        };
        let owned = |text: &str| vec![text.to_owned()];
        let site = json!({"id": {"in": ["site-id"]}});
        let in_web = json!({"project": site, "team": {"id": {"in": ["web-id"]}}});

        let file = linear_file_links(&owned("web"), &owned("site"));
        assert_eq!(asked(&file), std::slice::from_ref(&in_web));
        let picked = [file, linear_file_links(&owned("api-id"), &[])].concat();
        let api = json!({"team": {"id": {"in": ["api-id"]}}});
        assert_eq!(asked(&picked), [in_web, api]);
        let alone = linear_file_links(&[], &owned("site-id"));
        assert_eq!(asked(&alone), [json!({ "project": site })]);
        let elsewhere = linear_file_links(&owned("OPS"), &owned("Site"));
        assert_eq!(asked(&elsewhere), Vec::<Value>::new());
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
