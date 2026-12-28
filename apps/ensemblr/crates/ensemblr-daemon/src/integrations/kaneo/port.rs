//! The frozen control DTOs over Kaneo REST operations.
use super::{
    Arc, Failure, KaneoAccountId, Shared, accounts, cache, call, changed, reads, relations, sync,
};
use crate::control::ops::workspace::trackers::{Change, Issue, NewIssue};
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
    metadata_scoped(shared, id, force, None).await
}
/// Reads metadata for `id` in `shared`, filtering `organization` before applying limits.
/// `force` requests fresh tables; returns wire and control metadata.
/// # Errors
/// Returns sync failures or refuses an unknown organization.
pub(super) async fn metadata_scoped(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    force: bool,
    organization: Option<&str>,
) -> Result<super::super::tracker::IssueMetadata, Failure> {
    let cached = cache::tables(shared, id)?;
    if force
        || cached.projects.is_empty()
        || organization.is_some_and(|org| {
            !cached.organization_users.contains_key(org)
                || !cached.organization_labels.contains_key(org)
        })
    {
        sync::refresh(shared, id, true).await?;
    }
    let tables = cache::tables(shared, id)?;
    let tables = if let Some(organization) = organization {
        let ids = super::control::projects(shared, id, organization)?;
        scoped_tables(tables, &ids, organization)
    } else {
        tables
    };
    let account = accounts::get(shared, id)?;
    let containers = containers(&tables, &account.organizations);
    let control = crate::control::ops::workspace::trackers::Metadata {
        states: containers
            .iter()
            .flat_map(|p| {
                p.states.iter().map(
                    |s| crate::control::ops::workspace::trackers::WorkflowState {
                        id: s.id.clone(),
                        name: s.name.clone(),
                        kind: tables
                            .columns
                            .iter()
                            .find(|c| c.id == s.id)
                            .map(|c| state_kind(&c.slug, s.state)),
                        team_id: p.id.clone(),
                    },
                )
            })
            .collect(),
        teams: containers
            .iter()
            .map(|p| crate::control::ops::workspace::trackers::Team {
                id: p.id.clone(),
                key: None,
                name: p.name.clone(),
            })
            .collect(),
        users: tables
            .users
            .iter()
            .map(|u| crate::control::ops::workspace::trackers::Named {
                id: u.id.clone(),
                name: u.name.clone(),
            })
            .collect(),
        projects: Vec::new(),
        labels: tables
            .labels
            .iter()
            .take(250)
            .map(|l| crate::control::ops::workspace::trackers::Named {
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
/// Creates `new` as `account` through `shared`, returning its identity and any labels that failed after creation.
/// # Errors
/// Returns validation, service or metadata failures.
pub(super) async fn create(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    new: &NewIssue,
) -> Result<Issue, Failure> {
    let info = accounts::get(shared, account)?;
    let tables = cache::tables(shared, account)?;
    validate_choices(
        &tables,
        &new.team_id,
        new.assignee_id.as_deref(),
        &new.label_ids,
    )?;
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
    let mut body = json!({"title":new.title,"description":new.description.as_deref().unwrap_or_default(),"status":status,"priority":reads::priority_name(new.priority.unwrap_or_default())});
    if let (Some(assignee), Some(fields)) = (&new.assignee_id, body.as_object_mut()) {
        fields.insert("userId".to_owned(), json!(assignee));
    }
    let value = call::request::<ensemblr_kaneo::model::Task>(
        shared,
        account,
        "POST",
        &format!("/task/{}", call::segment(&new.team_id)),
        Some(body),
    )
    .await?;
    if let Err(error) = cache::upsert(shared, account, &value) {
        tracing::warn!(%error, issue = %value.id, "couldn't cache the created Kaneo issue");
    }
    let mut failed_labels = Vec::new();
    for label in &new.label_ids {
        let result = call::request::<Value>(
            shared,
            account,
            "PUT",
            &format!("/label/{}/task", call::segment(label)),
            Some(json!({"taskId":value.id})),
        )
        .await;
        if result.is_err() {
            failed_labels.push(
                tables
                    .labels
                    .iter()
                    .find(|known| known.id == *label)
                    .map_or_else(
                        || label.clone(),
                        |known| format!("{} ({label})", known.name),
                    ),
            );
        }
    }
    let control = created_identity(&info, &tables, &value);
    changed(shared);
    Ok(Issue {
        failed_labels,
        ..control
    })
}
/// Returns the created `task`'s control identity using snapshot `info` and `tables`, even if row conversion fails.
pub(super) fn created_identity(
    info: &ensemblr_protocol::KaneoAccountInfo,
    tables: &cache::Tables,
    task: &ensemblr_kaneo::model::Task,
) -> Issue {
    match reads::row(info, tables, task) {
        Ok(row) => reads::control(task, &row, info.id, tables),
        Err(error) => {
            tracing::warn!(%error, issue = %task.id, "couldn't interpret the created Kaneo issue");
            Issue {
                id: task.id.clone(),
                identifier: task.id.clone(),
                title: task.title.clone(),
                team_id: task.project_id.clone(),
                account_id: ensemblr_core::integrations::TrackerAccountRef::Kaneo(info.id)
                    .to_string(),
                description: task.description.clone(),
                ..Issue::default()
            }
        }
    }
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
    validate_choices(
        &tables,
        &task.project_id,
        change.assignee_id.as_deref(),
        &[],
    )?;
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
    let value = if let Some(parent) = &change.parent_id {
        relations::set_parent(shared, account, &task.id, parent).await?;
        task
    } else {
        let value = call::request::<ensemblr_kaneo::model::Task>(
            shared,
            account,
            "PATCH",
            &format!("/task/{}", call::segment(&task.id)),
            Some(Value::Object(fields)),
        )
        .await?;
        cache::upsert(shared, account, &value)?;
        value
    };
    let row = reads::row(&accounts::get(shared, account)?, &tables, &value)?;
    changed(shared);
    Ok(reads::control(&value, &row, account, &tables))
}

/// Builds numbering containers and ordered workflow choices from cached `tables`,
/// each with the name `organizations` gives the one it is in.
fn containers(
    tables: &cache::Tables,
    organizations: &[ensemblr_protocol::KaneoOrganization],
) -> Vec<ContainerChoice> {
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
                organization: organizations
                    .iter()
                    .find(|organization| organization.id.as_str() == p.workspace_id)
                    .map(|organization| organization.name.clone()),
                states: columns
                    .into_iter()
                    .map(|c| StateChoice {
                        id: c.id.clone(),
                        closed: KaneoStates::state(&c.slug, c.is_final).is_terminal(),
                        name: c.name.clone(),
                        state: Some(KaneoStates::state(&c.slug, c.is_final)),
                    })
                    .collect(),
            }
        })
        .collect::<Vec<_>>()
}

/// Validates `assignee` and `labels` against the organization owning `project` in `tables`.
/// Returns unit when every supplied choice belongs to the selected organization.
/// # Errors
/// Refuses unknown projects, foreign assignees and foreign labels before any write.
fn validate_choices(
    tables: &cache::Tables,
    project: &str,
    assignee: Option<&str>,
    labels: &[String],
) -> Result<(), Failure> {
    let organization = &tables
        .projects
        .iter()
        .find(|p| p.id == project)
        .ok_or(Failure::Unsupported)?
        .workspace_id;
    if assignee.filter(|id| !id.is_empty()).is_some_and(|id| {
        !tables
            .organization_users
            .get(organization)
            .is_some_and(|users| users.iter().any(|u| u.id == id))
    }) || labels.iter().any(|id| {
        !tables
            .organization_labels
            .get(organization)
            .is_some_and(|labels| labels.iter().any(|l| &l.id == id))
    }) {
        return Err(Failure::Unsupported);
    }
    Ok(())
}

/// Selects `organization`'s members, labels and `ids` projects from `tables`, returning confined tables.
fn scoped_tables(
    tables: cache::Tables,
    ids: &std::collections::HashSet<String>,
    organization: &str,
) -> cache::Tables {
    cache::Tables {
        projects: tables
            .projects
            .iter()
            .filter(|p| ids.contains(&p.id))
            .cloned()
            .collect(),
        columns: tables
            .columns
            .iter()
            .filter(|c| ids.contains(&c.project_id))
            .cloned()
            .collect(),
        users: tables
            .organization_users
            .get(organization)
            .cloned()
            .unwrap_or_default(),
        labels: tables
            .organization_labels
            .get(organization)
            .cloned()
            .unwrap_or_default(),
        ..tables
    }
}

/// Links `change`'s original before updating `id` through `account` in `shared`, returning the control row.
/// # Errors
/// Distinguishes a failed update after a successful link from failures before any write.
pub(super) async fn control_update(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
    change: &Change,
) -> Result<Issue, crate::control::ops::workspace::trackers::Trouble> {
    use crate::control::ops::workspace::trackers::Trouble;
    if let Some(original) = &change.duplicate_of {
        relations::duplicate(shared, account, id, original)
            .await
            .map_err(|error| super::problem::trouble(&error))?;
    }
    update(shared, account, id, change).await.map_err(|error| {
        if change.duplicate_of.is_some() {
            Trouble::DuplicateLinkedMoveFailed
        } else {
            super::problem::trouble(&error)
        }
    })
}

/// Names the control workflow type for `slug` and its classified `state`.
/// Returns the reserved duplicate/archive type or the serialized shared state.
fn state_kind(slug: &str, state: Option<ensemblr_core::integrations::IssueState>) -> String {
    match slug {
        "duplicate" | "archived" => slug.to_owned(),
        _ => state
            .and_then(|state| serde_json::to_value(state).ok())
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default(),
    }
}
