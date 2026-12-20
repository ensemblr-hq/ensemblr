//! The frozen control DTOs over Kaneo REST operations.
use super::{Arc, Failure, KaneoAccountId, Shared, accounts, cache, call, changed, reads, sync};
use crate::control::ops::workspace::linear::{Change, Issue, NewIssue};
use ensemblr_core::integrations::KaneoStates;
use ensemblr_protocol::{ContainerChoice, NamedChoice, StateChoice};
use serde_json::{Value, json};
/// Reads metadata for `id` from `shared`, refreshing when `force` is true.
/// # Errors
/// Returns metadata sync or storage failures.
pub(super) async fn metadata(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    force: bool,
) -> Result<super::super::tracker::IssueMetadata, Failure> {
    if force || cache::tables(shared, id)?.projects.is_empty() {
        sync::refresh(shared, id, true).await?;
    }
    let tables = cache::tables(shared, id)?;
    let account = accounts::get(shared, id)?;
    let containers = containers(&tables);
    let control = crate::control::ops::workspace::linear::Metadata {
        states: containers
            .iter()
            .flat_map(|p| {
                p.states
                    .iter()
                    .map(|s| crate::control::ops::workspace::linear::WorkflowState {
                        id: s.id.clone(),
                        name: s.name.clone(),
                        kind: s
                            .state
                            .and_then(|s| serde_json::to_value(s).ok())
                            .and_then(|v| v.as_str().map(str::to_owned)),
                        team_id: p.id.clone(),
                    })
            })
            .collect(),
        teams: containers
            .iter()
            .map(|p| crate::control::ops::workspace::linear::Named {
                id: p.id.clone(),
                name: p.name.clone(),
            })
            .collect(),
        users: tables
            .users
            .iter()
            .map(|u| crate::control::ops::workspace::linear::Named {
                id: u.id.clone(),
                name: u.name.clone(),
            })
            .collect(),
        projects: Vec::new(),
        labels: tables
            .labels
            .iter()
            .take(250)
            .map(|l| crate::control::ops::workspace::linear::Named {
                id: l.id.clone(),
                name: l.name.clone(),
            })
            .collect(),
        viewer: Some(account.user.id.clone()),
        truncated: tables.labels.len() > 250,
    };
    let wire = ensemblr_protocol::IssueMetadata {
        account: id.into(),
        viewer: account.user,
        containers,
        users: tables
            .users
            .iter()
            .map(|u| ensemblr_core::integrations::Person {
                id: u.id.clone(),
                name: u.name.clone(),
            })
            .collect(),
        projects: Vec::new(),
        labels: tables
            .labels
            .iter()
            .take(250)
            .map(|l| NamedChoice {
                id: l.id.clone(),
                name: l.name.clone(),
            })
            .collect(),
    };
    Ok(super::super::tracker::IssueMetadata {
        wire: Some(wire),
        control,
    })
}
/// Creates `new` as `account` through `shared`, returning the neutral control row.
/// # Errors
/// Returns validation, service or metadata failures.
pub(super) async fn create(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    new: &NewIssue,
) -> Result<Issue, Failure> {
    let tables = cache::tables(shared, account)?;
    let status = new
        .state_id
        .as_ref()
        .and_then(|id| {
            tables
                .columns
                .iter()
                .find(|c| c.id == *id && c.project_id == new.team_id)
        })
        .map_or("planned", |c| c.slug.as_str());
    let value=call::request::<ensemblr_kaneo::model::Task>(shared,account,"POST",&format!("/task/{}",call::segment(&new.team_id)),Some(json!({"title":new.title,"description":new.description,"status":status,"priority":reads::priority_name(new.priority.unwrap_or_default()),"userId":new.assignee_id}))).await?;
    for label in &new.label_ids {
        let _: Value = call::request(
            shared,
            account,
            "PUT",
            &format!("/label/{}/task", call::segment(label)),
            Some(json!({"taskId":value.id})),
        )
        .await?;
    }
    cache::upsert(shared, account, &value)?;
    let row = reads::row(&accounts::get(shared, account)?, &tables, &value)?;
    changed(shared);
    Ok(reads::control(&value, &row, account, &tables))
}
/// Applies `change` to `id` through `account` in `shared`.
/// # Errors
/// Returns validation, service or metadata failures.
pub(super) async fn update(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
    change: &Change,
) -> Result<Issue, Failure> {
    let task = reads::task(shared, account, id).await?;
    let tables = cache::tables(shared, account)?;
    let mut fields = serde_json::Map::new();
    if let Some(state) = &change.state_id {
        let column = tables
            .columns
            .iter()
            .find(|c| c.project_id == task.project_id && (c.id == *state || c.slug == *state))
            .ok_or(Failure::Unsupported)?;
        fields.insert("status".into(), json!(column.slug));
    }
    if let Some(value) = &change.title {
        fields.insert("title".into(), json!(value));
    }
    if let Some(value) = &change.description {
        fields.insert("description".into(), json!(value));
    }
    if let Some(value) = &change.assignee_id {
        fields.insert(
            "userId".into(),
            if value.is_empty() {
                Value::Null
            } else {
                json!(value)
            },
        );
    }
    if let Some(value) = change.priority {
        fields.insert("priority".into(), json!(reads::priority_name(value)));
    }
    let value = call::request::<ensemblr_kaneo::model::Task>(
        shared,
        account,
        "PATCH",
        &format!("/task/{}", call::segment(&task.id)),
        Some(Value::Object(fields)),
    )
    .await?;
    cache::upsert(shared, account, &value)?;
    let row = reads::row(&accounts::get(shared, account)?, &tables, &value)?;
    changed(shared);
    Ok(reads::control(&value, &row, account, &tables))
}

/// Builds numbering containers and ordered workflow choices from cached `tables`.
fn containers(tables: &cache::Tables) -> Vec<ContainerChoice> {
    tables
        .projects
        .iter()
        .map(|p| {
            let mut columns = tables
                .columns
                .iter()
                .filter(|c| c.project_id == p.id)
                .collect::<Vec<_>>();
            columns.sort_by(|a, b| a.position.total_cmp(&b.position));
            ContainerChoice {
                id: p.id.clone(),
                key: p.slug.clone(),
                name: p.name.clone(),
                states: columns
                    .into_iter()
                    .map(|c| StateChoice {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        state: Some(if c.is_final {
                            ensemblr_core::integrations::IssueState::Completed
                        } else {
                            KaneoStates::state(&c.slug, false)
                        }),
                    })
                    .collect(),
            }
        })
        .collect::<Vec<_>>()
}
