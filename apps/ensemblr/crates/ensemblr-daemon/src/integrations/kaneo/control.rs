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
    let ticket = call::request::<ensemblr_kaneo::model::Task>(
        shared,
        account,
        "GET",
        &format!(
            "/task/by-ticket-id/{}?workspaceSlug={}",
            call::segment(id),
            call::segment(&org.slug)
        ),
        None,
    )
    .await;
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
