//! Close-out alone may select a final column after a merge.
use super::{Arc, Failure, KaneoAccountId, Shared, cache, call, changed, reads};
use ensemblr_core::{
    Tracker,
    integrations::{KaneoColumn, KaneoStates},
    review::merge::{IssueCloseOut, LinkedIssue, UnconnectedTracker},
};
use ensemblr_kaneo::model::{Column, Task};
use ensemblr_protocol::IntegrationsNotice;
/// Completes `linked` through `shared`, leaving a final issue alone and
/// reporting absent accounts.
///
/// # Errors
/// [`UnconnectedTracker::Kaneo`] when no account, or more than one, matches
/// the issue. Accounts that can't be read, or an account whose server failed
/// the spec check, are a failure.
pub(super) async fn complete(
    shared: &Arc<Shared>,
    linked: &LinkedIssue,
) -> Result<IssueCloseOut, UnconnectedTracker> {
    let Tracker::Kaneo(reference) = &linked.tracker else {
        return Ok(IssueCloseOut::Failed);
    };
    let account = match super::implementation::account_in(shared, reference.organization.as_str()) {
        Ok(Some(account)) => account,
        Ok(None) => {
            super::super::feed::notice(
                shared,
                None,
                IntegrationsNotice::KaneoCloseOutSkipped {
                    organization: reference.organization.clone(),
                },
            );
            return Err(UnconnectedTracker::Kaneo);
        }
        Err(failure) => {
            tracing::warn!(%failure, "couldn't pick a Kaneo account, so the linked issue stays open");
            return Ok(IssueCloseOut::Failed);
        }
    };
    Ok(close(shared, account, reference.issue.as_str())
        .await
        .unwrap_or_else(|failure| {
            tracing::warn!(%failure, "couldn't complete the linked Kaneo issue");
            IssueCloseOut::Failed
        }))
}
/// Returns whether `task` is archived, or in one of its project's final
/// columns among `columns`: completed or canceled either way.
pub(super) fn finished(task: &Task, columns: &[Column]) -> bool {
    task.status == "archived"
        || columns.iter().any(|column| {
            column.project_id == task.project_id
                && (column.id == task.status || column.slug == task.status)
                && column.is_final
        })
}
/// Moves `id` as `account` in `shared` to its first final column.
/// # Errors
/// Returns authenticated read or edit failures.
async fn close(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
) -> Result<IssueCloseOut, Failure> {
    let task = reads::task(shared, account, id).await?;
    let columns: Vec<Column> = call::request(
        shared,
        account,
        "GET",
        &format!("/column/{}", call::segment(&task.project_id)),
        None,
    )
    .await?;
    if finished(&task, &columns) {
        return Ok(IssueCloseOut::AlreadyDone);
    }
    let states = columns
        .iter()
        .map(|c| KaneoColumn {
            id: c.id.clone(),
            slug: c.slug.clone(),
            position: c.position,
            is_final: c.is_final,
        })
        .collect::<Vec<_>>();
    let target = KaneoStates::completed(&states).ok_or(Failure::Unsupported)?;
    let completed: ensemblr_kaneo::model::Task = call::request(
        shared,
        account,
        "PATCH",
        &format!("/task/{}", call::segment(&task.id)),
        Some(serde_json::json!({"status":target.slug})),
    )
    .await?;
    cache::upsert(shared, account, &completed)?;
    changed(shared);
    Ok(IssueCloseOut::Closed)
}
