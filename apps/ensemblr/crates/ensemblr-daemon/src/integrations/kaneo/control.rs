//! Organization scoping for the shared control adapter.
use super::{KaneoAccountId, Shared, accounts, cache, call, problem};
use ensemblr_protocol::{Failure, TrackerProblem};
use std::{collections::HashSet, sync::Arc};

/// Returns the numbering projects owned by `organization` for `account` in `shared`.
///
/// # Errors
/// Returns a failure when the account or organization is unavailable.
pub(crate) fn projects(
    shared: &Shared,
    account: KaneoAccountId,
    organization: &str,
) -> Result<HashSet<String>, Failure> {
    let row = accounts::get(shared, account)?;
    if !row.organizations.iter().any(|o| o.id == organization) {
        return Err(problem::shared_failure(TrackerProblem::NotFound));
    }
    Ok(cache::tables(shared, account)?
        .projects
        .into_iter()
        .filter(|p| p.workspace_id == organization)
        .map(|p| p.id)
        .collect())
}

/// Resolves ticket or opaque `id` within `organization` for `account` in `shared`.
/// Returns its opaque issue id after verifying the numbering project's owner.
///
/// # Errors
/// Returns a missing or unreachable issue failure without issuing writes.
pub(crate) async fn issue(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    organization: &str,
    id: &str,
) -> Result<String, Failure> {
    let row = accounts::get(shared, account)?;
    let org = row
        .organizations
        .iter()
        .find(|o| o.id == organization)
        .ok_or_else(|| problem::shared_failure(TrackerProblem::NotFound))?;
    let ticket = if super::reads::is_ticket(id) {
        super::reads::by_ticket(shared, account, id, &org.slug).await
    } else {
        Err(problem::shared_failure(TrackerProblem::NotFound))
    };
    let task = match ticket {
        Ok(task) => task,
        Err(error) if problem::code(&error) == TrackerProblem::NotFound => {
            call::request::<ensemblr_kaneo::model::Task>(
                shared,
                account,
                "GET",
                &format!("/task/{}", call::segment(id)),
                None,
            )
            .await?
        }
        Err(error) => return Err(error),
    };
    if cache::tables(shared, account)?.projects.is_empty() {
        super::sync::refresh(shared, account, true).await?;
    }
    if !projects(shared, account, organization)?.contains(&task.project_id) {
        return Err(problem::shared_failure(TrackerProblem::NotFound));
    }
    Ok(task.id)
}

/// Reads the parent of the task `id`, already resolved, through `account` in
/// `shared`, with one request.
/// # Errors
/// Returns the REST or cache failure.
pub(crate) async fn parent(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
) -> Result<Option<crate::control::ops::workspace::trackers::Parent>, Failure> {
    let tables = cache::tables(shared, account)?;
    super::relations::parent(shared, account, id, &tables).await
}

/// Reads metadata confined to `organization` for `account` in `shared` before truncation.
/// # Errors
/// Returns metadata failures or refuses an unknown organization.
pub(crate) async fn metadata(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    organization: &str,
) -> Result<super::super::tracker::IssueMetadata, Failure> {
    super::port::metadata_scoped(shared, account, false, Some(organization)).await
}

/// Resolves `link` within `account` in `shared`, returning an opaque issue id.
/// Both link forms retain their organization; dashboard links also require the named project.
/// # Errors
/// Refuses unrecognized instances, unreachable organizations, and mismatched issue ownership.
pub(crate) async fn resolve_link(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    link: &str,
) -> Result<ensemblr_core::integrations::KaneoIssueId, Failure> {
    use ensemblr_core::kaneo_links::{self, KaneoLink};
    let row = accounts::get(shared, account)?;
    let parsed = kaneo_links::parse(&row.address, link)
        .ok_or_else(|| problem::shared_failure(TrackerProblem::NotFound))?;
    let (organization, key, project) = match parsed {
        KaneoLink::Key { organization, key } => {
            let owner = row
                .organizations
                .iter()
                .find(|o| o.slug == organization)
                .ok_or_else(|| problem::shared_failure(TrackerProblem::NotFound))?;
            (owner.id.clone(), key, None)
        }
        KaneoLink::Ids {
            organization,
            project,
            issue,
        } => (organization.to_string(), issue.to_string(), Some(project)),
    };
    let resolved = issue(shared, account, &organization, &key).await?;
    if let Some(project) = project {
        let task = super::reads::task(shared, account, &resolved).await?;
        if task.project_id != project.as_str() {
            return Err(problem::shared_failure(TrackerProblem::NotFound));
        }
    }
    Ok(ensemblr_core::integrations::KaneoIssueId::new(resolved))
}
