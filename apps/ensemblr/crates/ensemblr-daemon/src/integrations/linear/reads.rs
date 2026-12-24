//! The Issues view's requests (plan §1.2): merged reads that narrow (an
//! account that fails drops out by name, its rows left out, with a
//! notice), the issue by id or identifier refusing ambiguity, an account's
//! tables, and the user's edit, which may set any state.

use std::sync::Arc;

use ensemblr_core::integrations::{
    IssueState, LinearAccountId, LinearIssueId, LinearTeamId, Person, TeamRef, TrackerIssue,
    TrackerKey,
};
use ensemblr_linear::assets::strip_signatures_in;
use ensemblr_linear::model::{
    Issue, IssueDetail as LinearDetail, IssueUpdate, Metadata, Nodes, SearchIssues,
};
use ensemblr_linear::queries;
use ensemblr_protocol::{
    AccountFailure, Assignee, ContainerChoice, Failure, IntegrationsFailure, IntegrationsNotice,
    IntegrationsResponse, IssueComment, IssueDetail, IssueMetadata, IssuePatch, IssueScope,
    NamedChoice, Response, StateChoice, TrackerFilter, TrackerProblem,
};
use serde_json::{Map, Value, json};

use super::accounts::{self, Row};
use super::problem::Problem;
use super::{cache, call, comments, sync};
use crate::integrations::feed;
use crate::shared::Shared;

/// How many hits one account's search gives.
const SEARCH_FIRST: u64 = 50;

/// A narrowed read's entry for `row`.
fn narrowed(row: &Row, problem: TrackerProblem) -> AccountFailure {
    AccountFailure {
        account: row.id.into(),
        organization_name: row.organization_name.clone(),
        problem,
    }
}

/// Posts a feed notice for new `failures` and forgets accounts in `answered`
/// that recovered on this read.
fn notice_narrowed(shared: &Shared, failures: &[AccountFailure], answered: &[LinearAccountId]) {
    if super::newly_narrowed(shared, failures, answered) {
        feed::notice(
            shared,
            None,
            IntegrationsNotice::LinearNarrowed {
                failures: failures.to_vec(),
            },
        );
    }
}

/// Returns the cached list for `filter`. When `refresh` is set, refreshes
/// beforehand, forcing a full sync if true. `quiet` suppresses feed notices.
pub(super) async fn issues(
    shared: &Arc<Shared>,
    filter: &TrackerFilter,
    refresh: Option<bool>,
    quiet: bool,
) -> Result<Response, Failure> {
    let (live, gone) = super::reach(
        shared,
        filter.account.map(super::linear_account).transpose()?,
    )?;
    let outcomes = if let Some(force) = refresh {
        let ids: Vec<LinearAccountId> = live.iter().map(|row| row.id).collect();
        sync::each(shared, &ids, filter.scope, force).await
    } else {
        Vec::new()
    };
    let mut failures: Vec<AccountFailure> = gone
        .iter()
        .map(|row| narrowed(row, TrackerProblem::ReconnectRequired))
        .collect();
    let mut answering = Vec::new();
    for row in live {
        match outcomes.iter().find(|(account, _)| *account == row.id) {
            Some((_, Err(problem))) => failures.push(narrowed(&row, problem.linear())),
            _ => answering.push(row),
        }
    }
    let bit = scope_bit(filter.scope);
    let issues = cache::rows(
        shared,
        &answering,
        bit,
        filter.team.as_ref().map(LinearTeamId::new).as_ref(),
    );
    if !quiet {
        let answered: Vec<_> = outcomes
            .iter()
            .filter_map(|(id, result)| (*result == Ok(sync::ReadSource::Remote)).then_some(*id))
            .collect();
        notice_narrowed(shared, &failures, &answered);
    }
    Ok(Response::Integrations(IntegrationsResponse::Issues {
        issues,
        narrowed: failures,
    }))
}

/// A scope's bit in the cache.
const fn scope_bit(scope: IssueScope) -> i64 {
    use crate::integrations::local::{SCOPE_STARTED, SCOPE_UNSTARTED, SCOPE_WINDOW};
    match scope {
        IssueScope::Unstarted => SCOPE_UNSTARTED,
        IssueScope::Started => SCOPE_STARTED,
        IssueScope::Window => SCOPE_WINDOW,
    }
}

/// Returns Linear search hits for `phrase` from the requested `account`
/// and `team`, caching results. `started` refreshes the Started scope first.
pub(super) async fn search(
    shared: &Arc<Shared>,
    phrase: &str,
    account: Option<LinearAccountId>,
    team: Option<&LinearTeamId>,
    started: bool,
) -> Result<Response, Failure> {
    let (live, gone) = super::reach(shared, account)?;
    let mut failures: Vec<AccountFailure> = gone
        .iter()
        .map(|row| narrowed(row, TrackerProblem::ReconnectRequired))
        .collect();
    if started {
        let ids: Vec<LinearAccountId> = live.iter().map(|row| row.id).collect();
        sync::each(shared, &ids, IssueScope::Started, false).await;
    }
    let mut running = tokio::task::JoinSet::new();
    for row in &live {
        let (shared, account, phrase) = (Arc::clone(shared), row.id, phrase.to_owned());
        running.spawn(async move {
            let _credentials = accounts::credentials(&shared, account).read_owned().await;
            let found: Result<SearchIssues, Problem> = call::run(
                &shared,
                account,
                queries::SEARCH_ISSUES,
                json!({"term": phrase, "first": SEARCH_FIRST}),
            )
            .await;
            if let Ok(found) = &found {
                match cache::replace_search(&shared, account, &found.search_issues.nodes) {
                    Ok(true) => super::changed(&shared, None),
                    Ok(false) => {}
                    Err(error) => tracing::warn!(%error, "couldn't keep Linear's search hits"),
                }
            }
            (account, found)
        });
    }
    let mut issues = Vec::new();
    let mut answered = Vec::new();
    while let Some((account, found)) = next_read(&mut running).await {
        let Some(row) = live.iter().find(|row| row.id == account) else {
            continue;
        };
        match found {
            Ok(found) => {
                answered.push(account);
                let hits = found.search_issues.nodes;
                issues.extend(
                    hits.iter()
                        .filter(|hit| team.is_none_or(|team| hit.team.id == team.as_str()))
                        .map(|hit| tracker_issue(row, hit)),
                );
            }
            Err(problem) => failures.push(narrowed(row, problem.linear())),
        }
    }
    issues.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    notice_narrowed(shared, &failures, &answered);
    Ok(Response::Integrations(IntegrationsResponse::Issues {
        issues,
        narrowed: failures,
    }))
}

/// Returns the next completed account read, skipping tasks that did not return.
async fn next_read<T: 'static>(running: &mut tokio::task::JoinSet<T>) -> Option<T> {
    while let Some(done) = running.join_next().await {
        match done {
            Ok(answer) => return Some(answer),
            Err(error) => tracing::warn!(%error, "a Linear account read stopped"),
        }
    }
    None
}

/// `issue` of `row` as a row lists it.
pub(super) fn tracker_issue(row: &Row, issue: &Issue) -> TrackerIssue {
    TrackerIssue {
        key: TrackerKey::Linear {
            organization: row.organization.clone(),
            issue: LinearIssueId::new(issue.id.clone()),
        },
        identifier: issue.identifier.clone(),
        title: issue.title.clone(),
        url: issue.url.clone(),
        container: Some(
            TeamRef {
                id: LinearTeamId::new(issue.team.id.clone()),
                key: issue.team.key.clone(),
            }
            .into(),
        ),
        project_name: issue
            .project
            .as_ref()
            .and_then(|project| project.name.clone()),
        priority: cache::priority(issue.priority),
        state: super::mapping::of_linear(&issue.state.kind).unwrap_or(IssueState::Backlog),
        state_name: issue.state.name.clone(),
        assignee: issue.assignee.as_ref().map(|user| Person {
            id: user.id.clone(),
            name: user.name.clone(),
        }),
        viewer: Some(row.viewer_id.clone()),
        owner: Some(ensemblr_core::integrations::IssueOwner {
            id: row.organization.to_string(),
            name: row.organization_name.clone(),
        }),
        account: Some(row.id.into()),
        takers: Vec::new(),
        updated_at: issue.updated_at.clone(),
    }
}

/// Returns one issue's list fields from `account` by id or identifier.
pub(super) async fn lookup(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    issue: &str,
) -> Result<Issue, Problem> {
    let _credentials = accounts::credentials(shared, account).read_owned().await;
    let found: LinearDetail =
        call::run(shared, account, queries::ISSUE_LOOKUP, json!({"id": issue})).await?;
    found.issue.ok_or(Problem::NotFound)
}

/// One issue of `account` by id or identifier, from Linear, with its
/// description and comments; kept in the cache.
pub(super) async fn fetch_detail(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    issue: &str,
) -> Result<Issue, Problem> {
    let _credentials = accounts::credentials(shared, account).read_owned().await;
    let found: LinearDetail =
        call::run(shared, account, queries::ISSUE_DETAIL, json!({"id": issue})).await?;
    let found = found.issue.ok_or(Problem::NotFound)?;
    let found = comments::complete(shared, account, found).await;
    match cache::upsert(shared, account, std::slice::from_ref(&found), 0) {
        Ok(true) => super::changed(shared, None),
        Ok(false) => {}
        Err(error) => tracing::debug!(%error, "couldn't keep a Linear issue's list fields"),
    }
    Ok(found)
}

/// The one account `issue` (an id or an identifier) is in, and it: the
/// account named, or every reachable account. Multiple matches are refused.
pub(super) async fn resolve(
    shared: &Arc<Shared>,
    named: Option<LinearAccountId>,
    issue: &str,
) -> Result<(Row, Issue), Failure> {
    let (live, gone) = super::reach(shared, named)?;
    if let (Some(account), Some(_)) = (named, gone.first()) {
        return Err(Problem::ReconnectRequired.failure(account, issue));
    }
    if live.is_empty() {
        return Err(Failure::Integrations(
            IntegrationsFailure::LinearNotConnected,
        ));
    }
    let candidates: Vec<LinearAccountId> = live.iter().map(|row| row.id).collect();
    let mut running = tokio::task::JoinSet::new();
    for account in candidates {
        let (shared, issue) = (Arc::clone(shared), issue.to_owned());
        running.spawn(async move { (account, fetch_detail(&shared, account, &issue).await) });
    }
    let mut hits = Vec::new();
    let mut problem = None;
    while let Some((account, found)) = next_read(&mut running).await {
        match found {
            Ok(found) => hits.push((account, found)),
            Err(Problem::NotFound | Problem::Invalid) => {}
            Err(other) => problem = Some((account, other)),
        }
    }
    if hits.len() == 1
        && named.is_none()
        && let Some((account, problem)) = problem
    {
        return Err(problem.failure(account, issue));
    }
    match hits.len() {
        1 => {
            let (account, found) = hits.remove(0);
            let row = live
                .into_iter()
                .find(|row| row.id == account)
                .ok_or(Failure::Internal)?;
            Ok((row, found))
        }
        0 => Err(problem.map_or_else(
            || {
                Failure::Integrations(IntegrationsFailure::LinearNotFound {
                    issue: issue.to_owned(),
                })
            },
            |(account, problem)| problem.failure(account, issue),
        )),
        _ => {
            let mut accounts: Vec<LinearAccountId> =
                hits.iter().map(|(account, _)| *account).collect();
            accounts.sort_by_key(|account| live.iter().position(|row| row.id == *account));
            Err(Failure::Integrations(
                IntegrationsFailure::LinearAmbiguousAccount { accounts },
            ))
        }
    }
}

/// `LinearIssue`.
#[cfg(test)]
pub(super) async fn issue(
    shared: &Arc<Shared>,
    account: Option<LinearAccountId>,
    issue: &str,
) -> Result<IssueDetail, Failure> {
    let (row, found) = resolve(shared, account, issue).await?;
    Ok(detail(shared, &row, &found))
}

/// `found` as the Issues view's detail shows it: every image address
/// without its signature, comments oldest first.
pub(super) fn detail(shared: &Shared, row: &Row, found: &Issue) -> IssueDetail {
    let host = uploads_host(shared);
    let mut comments: Vec<IssueComment> = found
        .comments
        .as_ref()
        .map(|comments| comments.nodes.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|comment| IssueComment {
            id: comment.id,
            author: comment.user.and_then(|user| user.name),
            body: strip_signatures_in(&comment.body, &host),
            created_at: comment.created_at,
        })
        .collect();
    comments.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    IssueDetail {
        due_date: None,
        issue: tracker_issue(row, found),
        state_id: found.state.id.clone(),
        state_name: found.state.name.clone(),
        description: found
            .description
            .as_deref()
            .map(|text| strip_signatures_in(text, &host)),
        comments,
        labels: Vec::new(),
        comments_incomplete: found.comments.as_ref().is_some_and(Nodes::has_next_page),
        cycle: found.cycle.as_ref().and_then(|cycle| {
            cycle
                .name
                .clone()
                .or_else(|| cycle.number.map(|number| format!("Cycle {number}")))
        }),
        branch_name: found.branch_name.clone(),
    }
}

/// The uploads host this daemon's Linear serves images from.
pub(super) fn uploads_host(shared: &Shared) -> String {
    shared
        .config
        .integrations
        .linear
        .as_ref()
        .map(|endpoints| endpoints.uploads_host.clone())
        .unwrap_or_default()
}

/// Fetches `account`'s tables and keeps them.
pub(super) async fn load_metadata(
    shared: &Arc<Shared>,
    account: LinearAccountId,
) -> Result<Metadata, Problem> {
    let _credentials = accounts::credentials(shared, account).read_owned().await;
    let metadata: Metadata = call::run(shared, account, queries::METADATA, json!({})).await?;
    if let Err(error) = cache::put_metadata(shared, account, &metadata) {
        tracing::debug!(%error, "couldn't keep a Linear account's tables");
    }
    Ok(metadata)
}

/// `account`'s tables: kept ones younger than five minutes, else fetched.
pub(super) async fn tables(
    shared: &Arc<Shared>,
    account: LinearAccountId,
) -> Result<Metadata, Problem> {
    if let Some((metadata, at)) = cache::metadata(shared, account)
        && super::now_ms().saturating_sub(at) < 5 * 60 * 1000
    {
        return Ok(metadata);
    }
    load_metadata(shared, account).await
}

/// Returns the account’s editor tables. With `force`, bypasses cached tables.
pub(super) async fn metadata(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    force: bool,
) -> Result<Response, Failure> {
    let row = accounts::get(shared, account).ok_or(Failure::Integrations(
        IntegrationsFailure::UnknownLinearAccount { account },
    ))?;
    let found = if force {
        load_metadata(shared, row.id).await
    } else {
        tables(shared, row.id).await
    };
    let metadata = found.map_err(|problem| problem.failure(account, ""))?;
    let named = |items: &[ensemblr_linear::model::Named]| {
        items
            .iter()
            .map(|item| NamedChoice {
                id: item.id.clone(),
                name: item.name.clone(),
            })
            .collect::<Vec<_>>()
    };
    let teams = metadata
        .teams
        .nodes
        .iter()
        .map(|team| {
            let mut states = team.states.nodes.clone();
            states.sort_by(|a, b| a.position.total_cmp(&b.position));
            ContainerChoice {
                id: team.id.clone(),
                key: team.key.clone(),
                name: team.name.clone(),
                states: states
                    .into_iter()
                    .map(|state| StateChoice {
                        state: super::mapping::of_linear(&state.kind),
                        id: state.id,
                        name: state.name,
                    })
                    .collect(),
            }
        })
        .collect();
    let person = |user: &ensemblr_linear::model::User| Person {
        id: user.id.clone(),
        name: user.name.clone(),
    };
    Ok(Response::Integrations(
        IntegrationsResponse::IssueMetadata {
            metadata: IssueMetadata {
                account: account.into(),
                viewer: person(&metadata.viewer),
                containers: teams,
                users: metadata.users.nodes.iter().map(person).collect(),
                projects: named(&metadata.projects.nodes),
                labels: named(&metadata.issue_labels.nodes),
            },
        },
    ))
}

/// `patch` as Linear's `IssueUpdateInput`.
fn input(patch: &IssuePatch) -> Value {
    let mut input = Map::new();
    if let Some(title) = &patch.title {
        input.insert("title".to_owned(), json!(title));
    }
    if let Some(description) = &patch.description {
        input.insert("description".to_owned(), json!(description));
    }
    if let Some(state) = &patch.state {
        input.insert("stateId".to_owned(), json!(state));
    }
    match &patch.assignee {
        Some(Assignee::Nobody) => {
            input.insert("assigneeId".to_owned(), Value::Null);
        }
        Some(Assignee::User { id }) => {
            input.insert("assigneeId".to_owned(), json!(id));
        }
        None => {}
    }
    if let Some(priority) = patch.priority {
        input.insert("priority".to_owned(), json!(priority.min(4)));
    }
    Value::Object(input)
}

/// Writes `input` onto `issue` as `account`: the issue as it is now, kept
/// in the cache; the Backlog hears of it.
pub(super) async fn write(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    issue: &str,
    input: Value,
) -> Result<Issue, Problem> {
    let _credentials = accounts::credentials(shared, account).read_owned().await;
    let updated: IssueUpdate = call::run(
        shared,
        account,
        queries::ISSUE_UPDATE,
        json!({"id": issue, "input": input}),
    )
    .await?;
    let updated = updated
        .issue_update
        .issue
        .filter(|_| updated.issue_update.success)
        .ok_or(Problem::Invalid)?;
    if let Err(error) = cache::upsert(
        shared,
        account,
        std::slice::from_ref(&updated),
        crate::integrations::local::SCOPE_WINDOW,
    ) {
        tracing::warn!(%error, "couldn't keep a Linear issue after writing it");
    }
    super::changed(shared, Some(&LinearIssueId::new(updated.id.clone())));
    Ok(comments::complete(shared, account, updated).await)
}

/// `UpdateIssue`: the user's edit; any state.
pub(super) async fn update(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    issue: &LinearIssueId,
    patch: &IssuePatch,
) -> Result<Response, Failure> {
    let row = accounts::get(shared, account).ok_or(Failure::Integrations(
        IntegrationsFailure::UnknownLinearAccount { account },
    ))?;
    let updated = write(shared, account, issue.as_str(), input(patch))
        .await
        .map_err(|problem| problem.failure(account, issue.as_str()))?;
    Ok(Response::Integrations(IntegrationsResponse::Issue {
        detail: Box::new(detail(shared, &row, &updated)),
    }))
}

#[cfg(test)]
mod tests {
    /// An aborted account read does not discard other answers.
    #[tokio::test]
    async fn a_join_error_does_not_discard_the_next_account_result() {
        let mut running = tokio::task::JoinSet::new();
        running.spawn(std::future::pending::<i32>()).abort();
        tokio::task::yield_now().await;
        running.spawn(async { 42 });

        assert_eq!(super::next_read(&mut running).await, Some(42));
    }
}
