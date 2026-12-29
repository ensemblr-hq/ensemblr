//! The control port's real backend (plan §2.5 Control port): data and
//! account resolution only, behind phase 12's rules, which run in front
//! of it unchanged. An account is the Machine's local id as text; one that
//! must be connected again isn't offered, so with none left every op says
//! Linear isn't connected.

use std::sync::Arc;

use ensemblr_core::integrations::{LinearAccountId, LinearIssueId};
use ensemblr_linear::assets::strip_signatures_in;
use ensemblr_linear::model::{CommentCreate, Issue as Found, IssueCreate, Metadata as Tables};
use ensemblr_linear::queries;
use ensemblr_protocol::IssueScope;
use serde_json::{Map, Value, json};

use super::problem::Problem;
use super::{accounts, cache, call, reads, sync};
use crate::control::ops::workspace::trackers::{
    Answer, Change, Issue, IssueComment, Metadata, Named, NewIssue, Parent, Team, Trouble,
    WorkflowState,
};
use crate::shared::Shared;

/// The daemon's Linear, behind the control port.
#[derive(Debug, Default)]
pub(crate) struct Daemon;

/// Parses the local account id `id`; `NotConnected` when it isn't one.
fn account(id: &str) -> Result<LinearAccountId, Trouble> {
    id.parse().map_err(|_| Trouble::NotConnected)
}

/// Converts `found` into the issue exposed for `account`, using `shared`
/// for the uploads host and `names` for workflow state labels.
pub(super) fn issue(
    shared: &Shared,
    account: &str,
    found: &Found,
    names: Option<&Tables>,
) -> Issue {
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
        project: found.project.clone().map(super::project_ref),
        state_id: found.state.id.clone(),
        state: Some(state),
        assignee_id: found.assignee.as_ref().map(|user| user.id.clone()),
        priority: cache::priority(found.priority),
        url: Some(found.url.clone()),
        account_id: account.to_owned(),
        failed_labels: Vec::new(),
        description: found
            .description
            .as_deref()
            .map(|text| strip_signatures_in(text, &host)),
        cycle: found.cycle.as_ref().and_then(|cycle| cycle.name.clone()),
        parent_unavailable: false,
        parent: found.parent.as_ref().map(|parent| Parent {
            id: parent.id.clone(),
            identifier: parent.identifier.clone(),
        }),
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
pub(super) fn metadata(tables: &Tables) -> Metadata {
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
                    kind: super::mapping::of_linear(&state.kind).map(|_| state.kind.clone()),
                    team_id: team.id.clone(),
                })
            })
            .collect(),
        teams: tables
            .teams
            .nodes
            .iter()
            .map(|team| Team {
                id: team.id.clone(),
                key: Some(team.key.clone()),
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
///
/// # Errors
///
/// The account, network or API refusal.
pub(super) async fn list(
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
        .map_err(Problem::trouble)?;
        return Ok(found
            .search_issues
            .nodes
            .iter()
            .filter(|hit| team.is_none_or(|team| hit.team.id == team))
            .map(|hit| issue(shared, id, hit, names.as_ref()))
            .collect());
    }
    let outcomes = sync::each(shared, &[account], IssueScope::Window, refresh).await;
    if let Some((_, Err(problem))) = outcomes.first() {
        return Err(problem.trouble());
    }
    let found = cache::found(shared, account, team).map_err(|error| {
        tracing::warn!(%error, "couldn't read the Linear cache");
        Trouble::Network
    })?;
    Ok(found
        .iter()
        .map(|found| issue(shared, id, found, names.as_ref()))
        .collect())
}

impl Daemon {
    /// Lists connected local account ids in `shared`, excluding reconnection requirements.
    pub(crate) fn accounts(shared: &Shared) -> Vec<String> {
        accounts::all(shared)
            .into_iter()
            .filter(|row| !row.reconnect)
            .map(|row| row.id.to_string())
            .collect()
    }

    /// Comments `body` as `account` on issue `wanted` and returns the comment id.
    ///
    /// # Errors
    /// Returns the account, transport or API refusal.
    pub(crate) fn comment<'a>(
        shared: &'a Arc<Shared>,
        account: LinearAccountId,
        wanted: &'a str,
        body: &'a str,
    ) -> Answer<'a, String> {
        Box::pin(async move {
            let _credentials = accounts::credentials(shared, account).read_owned().await;
            let made: CommentCreate = call::run(
                shared,
                account,
                queries::COMMENT_CREATE,
                json!({"input": {"issueId": wanted, "body": body}}),
            )
            .await
            .map_err(Problem::trouble)?;
            let comment = made
                .comment_create
                .comment
                .filter(|_| made.comment_create.success)
                .ok_or(Trouble::InvalidRequest)?;
            super::changed(shared, Some(&LinearIssueId::new(wanted)));
            Ok(comment.id)
        })
    }

    /// Files `new` as `account` and returns the new issue.
    ///
    /// # Errors
    /// Returns the account, transport or API refusal.
    pub(crate) fn create<'a>(
        shared: &'a Arc<Shared>,
        account: LinearAccountId,
        new: &'a NewIssue,
    ) -> Answer<'a, Issue> {
        Box::pin(async move {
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
            .map_err(Problem::trouble)?;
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
            Ok(issue(shared, &account.to_string(), &found, None))
        })
    }

    /// Applies `change` to `wanted` through `account` in `shared`, returning the updated issue.
    ///
    /// # Errors
    /// Returns the account, transport or API refusal from the update.
    pub(crate) fn update<'a>(
        shared: &'a Arc<Shared>,
        account: LinearAccountId,
        wanted: &'a str,
        change: &'a Change,
    ) -> Answer<'a, Issue> {
        Box::pin(async move {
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
                (
                    "parentId",
                    change
                        .parent_id
                        .as_ref()
                        .map(|id| json!((!id.is_empty()).then_some(id))),
                ),
            ]);
            if let Some(original) = &change.duplicate_of {
                duplicate(shared, account, wanted, original).await?;
            }
            let found = reads::write(shared, account, wanted, fields)
                .await
                .map_err(|error| {
                    if change.duplicate_of.is_some() {
                        Trouble::DuplicateLinkedMoveFailed
                    } else {
                        error.trouble()
                    }
                })?;
            Ok(issue(shared, &account.to_string(), &found, None))
        })
    }
}

/// Ensures `wanted` links `original` through `account` in `shared`, returning unit.
/// # Errors
/// Returns a tracker failure before any state update; an existing link succeeds without a write.
async fn duplicate(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    wanted: &str,
    original: &str,
) -> Result<(), Trouble> {
    let _credentials = accounts::credentials(shared, account).read_owned().await;
    if has_duplicate(shared, account, wanted, original).await? {
        return Ok(());
    }
    let result: Value = call::run(
        shared,
        account,
        queries::ISSUE_RELATION_CREATE,
        json!({"input":{"issueId":wanted,"relatedIssueId":original,"type":"duplicate"}}),
    )
    .await
    .map_err(Problem::trouble)?;
    if result
        .pointer("/issueRelationCreate/success")
        .and_then(Value::as_bool)
        != Some(true)
    {
        return Err(Trouble::InvalidRequest);
    }
    Ok(())
}

/// Checks outgoing duplicate relations from `wanted` to `original` through `account` in `shared`.
/// Returns whether that exact link exists; the caller holds the credential guard.
/// # Errors
/// Returns transport failures or malformed pagination rather than risking a repeated mutation.
async fn has_duplicate(
    shared: &Arc<Shared>,
    account: LinearAccountId,
    wanted: &str,
    original: &str,
) -> Result<bool, Trouble> {
    let mut after: Option<String> = None;
    loop {
        let existing: Value = call::run(
            shared,
            account,
            queries::ISSUE_DUPLICATE_RELATIONS,
            json!({"id":wanted,"after":after}),
        )
        .await
        .map_err(Problem::trouble)?;
        let relations = existing
            .pointer("/issue/relations")
            .ok_or(Trouble::InvalidRequest)?;
        let nodes = relations["nodes"]
            .as_array()
            .ok_or(Trouble::InvalidRequest)?;
        if nodes.iter().any(|node| {
            node["type"] == "duplicate"
                && node.pointer("/relatedIssue/id").and_then(Value::as_str) == Some(original)
        }) {
            return Ok(true);
        }
        if relations
            .pointer("/pageInfo/hasNextPage")
            .and_then(Value::as_bool)
            != Some(true)
        {
            return Ok(false);
        }
        let cursor = relations
            .pointer("/pageInfo/endCursor")
            .and_then(Value::as_str)
            .ok_or(Trouble::InvalidRequest)?;
        if after.as_deref() == Some(cursor) || nodes.is_empty() {
            return Err(Trouble::InvalidRequest);
        }
        after = Some(cursor.to_owned());
    }
}
