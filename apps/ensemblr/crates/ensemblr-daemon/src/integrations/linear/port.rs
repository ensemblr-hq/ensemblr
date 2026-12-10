//! The control port's real backend (plan §2.5 Control port): data and
//! account resolution only, behind phase 12's rules, which run in front
//! of it unchanged. An account is the Machine's local id as text; one that
//! must be connected again isn't offered, so with none left every op says
//! Linear isn't connected.

use std::sync::Arc;

use ensemblr_core::integrations::{
    IssueState, LinearAccountId, LinearIssueId, LinearOrganizationId,
};
use ensemblr_linear::assets::strip_signatures_in;
use ensemblr_linear::model::{CommentCreate, Issue as Found, IssueCreate, Metadata as Tables};
use ensemblr_linear::queries;
use ensemblr_protocol::LinearScope;
use serde_json::{Map, Value, json};

use super::problem::Problem;
use super::{accounts, cache, call, reads, sync};
use crate::control::ops::workspace::linear::{
    Answer, Backend, Change, Issue, IssueComment, Metadata, Named, NewIssue, Trouble, WorkflowState,
};
use crate::shared::Shared;

/// The daemon's Linear, behind the control port.
#[derive(Debug, Default)]
pub(crate) struct Daemon;

fn account(id: &str) -> Result<LinearAccountId, Trouble> {
    id.parse().map_err(|_| Trouble::NotConnected)
}

fn troubled(problem: Problem) -> Trouble {
    problem.trouble()
}

/// Converts `found` into the issue exposed for `account`, using `shared`
/// for the uploads host and `names` for workflow state labels.
fn issue(shared: &Shared, account: &str, found: &Found, names: Option<&Tables>) -> Issue {
    let host = reads::uploads_host(shared);
    let state = names
        .and_then(|tables| {
            tables
                .teams
                .nodes
                .iter()
                .flat_map(|team| team.states.nodes.iter())
                .find(|state| state.id == found.state.id)
                .map(|state| state.name.clone())
        })
        .unwrap_or_else(|| found.state.name.clone());
    Issue {
        id: found.id.clone(),
        identifier: found.identifier.clone(),
        title: found.title.clone(),
        team_id: found.team.id.clone(),
        team_key: found.team.key.clone(),
        state_id: found.state.id.clone(),
        state: Some(state),
        assignee_id: found.assignee.as_ref().map(|user| user.id.clone()),
        priority: cache::priority(found.priority),
        url: Some(found.url.clone()),
        account_id: account.to_owned(),
        description: found
            .description
            .as_deref()
            .map(|text| strip_signatures_in(text, &host)),
        cycle: found.cycle.as_ref().and_then(|cycle| cycle.name.clone()),
        comments: found
            .comments
            .as_ref()
            .map(|comments| {
                let mut comments: Vec<IssueComment> = comments
                    .nodes
                    .iter()
                    .map(|comment| IssueComment {
                        id: comment.id.clone(),
                        body: strip_signatures_in(&comment.body, &host),
                        author: comment.user.as_ref().and_then(|user| user.name.clone()),
                        created_at: comment.created_at.clone(),
                    })
                    .collect();
                comments.sort_by(|a, b| a.created_at.cmp(&b.created_at));
                comments
            })
            .unwrap_or_default(),
    }
}

/// `tables` as the op's metadata.
fn metadata(tables: &Tables) -> Metadata {
    let named = |items: &[ensemblr_linear::model::Named]| {
        items
            .iter()
            .map(|item| Named {
                id: item.id.clone(),
                name: item.name.clone(),
            })
            .collect()
    };
    Metadata {
        states: tables
            .teams
            .nodes
            .iter()
            .flat_map(|team| {
                team.states.nodes.iter().map(|state| WorkflowState {
                    id: state.id.clone(),
                    name: state.name.clone(),
                    kind: IssueState::of_linear(&state.kind).map(|_| state.kind.clone()),
                    team_id: team.id.clone(),
                })
            })
            .collect(),
        teams: tables
            .teams
            .nodes
            .iter()
            .map(|team| Named {
                id: team.id.clone(),
                name: team.name.clone(),
            })
            .collect(),
        users: tables
            .users
            .nodes
            .iter()
            .map(|user| Named {
                id: user.id.clone(),
                name: user.name.clone(),
            })
            .collect(),
        projects: named(&tables.projects.nodes),
        labels: named(&tables.issue_labels.nodes),
        viewer: Some(tables.viewer.id.clone()),
        truncated: tables.truncated(),
    }
}

/// `entries` as an input object, the `None`s left out.
fn input(entries: Vec<(&str, Option<Value>)>) -> Value {
    let mut input = Map::new();
    for (key, value) in entries {
        if let Some(value) = value {
            input.insert(key.to_owned(), value);
        }
    }
    Value::Object(input)
}

/// Lists one account's Window rows or live matches for `query`, optionally
/// filtered by `team`. A `refresh` requests a new full Window sync.
async fn list(
    shared: &Arc<Shared>,
    id: &str,
    query: Option<&str>,
    team: Option<&str>,
    refresh: bool,
) -> Result<Vec<Issue>, Trouble> {
    let account = account(id)?;
    let names = cache::metadata(shared, account).map(|(tables, _)| tables);
    if let Some(query) = query {
        let _credentials = accounts::credentials(shared, account).read_owned().await;
        let found: ensemblr_linear::model::SearchIssues = call::run(
            shared,
            account,
            queries::SEARCH_ISSUES,
            json!({"term": query, "first": 50}),
        )
        .await
        .map_err(troubled)?;
        return Ok(found
            .search_issues
            .nodes
            .iter()
            .filter(|hit| team.is_none_or(|team| hit.team.id == team))
            .map(|hit| issue(shared, id, hit, names.as_ref()))
            .collect());
    }
    let outcomes = sync::each(shared, &[account], LinearScope::Window, refresh).await;
    if let Some((_, Err(problem))) = outcomes.first() {
        return Err(troubled(*problem));
    }
    Ok(cache::found(shared, account, team)
        .iter()
        .map(|found| issue(shared, id, found, names.as_ref()))
        .collect())
}

impl Backend for Daemon {
    fn accounts(&self, shared: &Shared) -> Vec<String> {
        accounts::all(shared)
            .into_iter()
            .filter(|row| !row.reconnect)
            .map(|row| row.id.to_string())
            .collect()
    }

    fn account_for(&self, shared: &Shared, organization: &str) -> Option<String> {
        accounts::by_organization(shared, &LinearOrganizationId::new(organization))
            .filter(|row| !row.reconnect)
            .map(|row| row.id.to_string())
    }

    fn issues<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: &'a str,
        query: Option<&'a str>,
        team: Option<&'a str>,
        refresh: bool,
    ) -> Answer<'a, Vec<Issue>> {
        Box::pin(list(shared, account, query, team, refresh))
    }

    /// Returns one issue's list fields for account `id` and id or key `wanted`.
    fn lookup<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        id: &'a str,
        wanted: &'a str,
    ) -> Answer<'a, Option<Issue>> {
        Box::pin(async move {
            match reads::lookup(shared, account(id)?, wanted).await {
                Ok(found) => Ok(Some(issue(shared, id, &found, None))),
                Err(Problem::NotFound | Problem::Invalid) => Ok(None),
                Err(problem) => Err(troubled(problem)),
            }
        })
    }

    fn issue<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        id: &'a str,
        wanted: &'a str,
    ) -> Answer<'a, Option<Issue>> {
        Box::pin(async move {
            let account = account(id)?;
            match reads::fetch_detail(shared, account, wanted).await {
                Ok(found) => {
                    let names = cache::metadata(shared, account).map(|(tables, _)| tables);
                    Ok(Some(issue(shared, id, &found, names.as_ref())))
                }
                Err(Problem::NotFound | Problem::Invalid) => Ok(None),
                Err(problem) => Err(troubled(problem)),
            }
        })
    }

    fn metadata<'a>(&'a self, shared: &'a Arc<Shared>, id: &'a str) -> Answer<'a, Metadata> {
        Box::pin(async move {
            let tables = reads::tables(shared, account(id)?)
                .await
                .map_err(troubled)?;
            Ok(metadata(&tables))
        })
    }

    /// Comments as account `id` on issue `wanted` and returns the comment id.
    fn comment<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        id: &'a str,
        wanted: &'a str,
        body: &'a str,
    ) -> Answer<'a, String> {
        Box::pin(async move {
            let account = account(id)?;
            let _credentials = accounts::credentials(shared, account).read_owned().await;
            let made: CommentCreate = call::run(
                shared,
                account,
                queries::COMMENT_CREATE,
                json!({"input": {"issueId": wanted, "body": body}}),
            )
            .await
            .map_err(troubled)?;
            let comment = made
                .comment_create
                .comment
                .filter(|_| made.comment_create.success)
                .ok_or(Trouble::InvalidRequest)?;
            super::changed(shared, Some(&LinearIssueId::new(wanted)));
            Ok(comment.id)
        })
    }

    /// Files `new` as account `id` and returns the new issue.
    fn create<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        id: &'a str,
        new: &'a NewIssue,
    ) -> Answer<'a, Issue> {
        Box::pin(async move {
            let account = account(id)?;
            let _credentials = accounts::credentials(shared, account).read_owned().await;
            let fields = input(vec![
                ("teamId", Some(json!(new.team_id))),
                ("title", Some(json!(new.title))),
                (
                    "description",
                    new.description.as_ref().map(|text| json!(text)),
                ),
                ("stateId", new.state_id.as_ref().map(|state| json!(state))),
                (
                    "assigneeId",
                    new.assignee_id.as_ref().map(|user| json!(user)),
                ),
                ("priority", new.priority.map(|priority| json!(priority))),
                (
                    "labelIds",
                    (!new.label_ids.is_empty()).then(|| json!(new.label_ids)),
                ),
                (
                    "projectId",
                    new.project_id.as_ref().map(|project| json!(project)),
                ),
            ]);
            let made: IssueCreate = call::run(
                shared,
                account,
                queries::ISSUE_CREATE,
                json!({"input": fields}),
            )
            .await
            .map_err(troubled)?;
            let found = made
                .issue_create
                .issue
                .filter(|_| made.issue_create.success)
                .ok_or(Trouble::InvalidRequest)?;
            if let Err(error) = cache::upsert(
                shared,
                account,
                std::slice::from_ref(&found),
                crate::integrations::local::SCOPE_WINDOW,
            ) {
                tracing::warn!(%error, "couldn't keep a new Linear issue");
            }
            super::changed(shared, Some(&LinearIssueId::new(found.id.clone())));
            Ok(issue(shared, id, &found, None))
        })
    }

    fn update<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        id: &'a str,
        wanted: &'a str,
        change: &'a Change,
    ) -> Answer<'a, Issue> {
        Box::pin(async move {
            let account = account(id)?;
            let fields = input(vec![
                (
                    "stateId",
                    change.state_id.as_ref().map(|state| json!(state)),
                ),
                (
                    "assigneeId",
                    change.assignee_id.as_ref().map(|user| json!(user)),
                ),
                ("priority", change.priority.map(|priority| json!(priority))),
                ("title", change.title.as_ref().map(|title| json!(title))),
                (
                    "description",
                    change.description.as_ref().map(|text| json!(text)),
                ),
            ]);
            let found = reads::write(shared, account, wanted, fields)
                .await
                .map_err(troubled)?;
            Ok(issue(shared, id, &found, None))
        })
    }
}
