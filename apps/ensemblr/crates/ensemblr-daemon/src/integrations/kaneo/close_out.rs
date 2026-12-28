//! Close-out alone may select a final column after a merge.
use super::{Arc, Failure, Implementation, KaneoAccountId, Shared, cache, call, changed, reads};
use crate::integrations::tracker::TrackerAccounts as _;
use ensemblr_core::{
    Tracker,
    integrations::{KaneoColumn, KaneoStates},
    review::merge::{IssueCloseOut, LinkedIssue, UnconnectedTracker},
};
use ensemblr_protocol::IntegrationsNotice;
/// Completes `linked` through `shared`, leaving a final issue alone and
/// reporting absent accounts.
///
/// # Errors
/// [`UnconnectedTracker::Kaneo`] when no account, or more than one, matches
/// the issue. An account whose server failed the spec check is a failure.
pub(super) async fn complete(
    shared: &Arc<Shared>,
    linked: &LinkedIssue,
) -> Result<IssueCloseOut, UnconnectedTracker> {
    let Tracker::Kaneo(reference) = &linked.tracker else {
        return Ok(IssueCloseOut::Failed);
    };
    let Some(ensemblr_core::integrations::TrackerAccountRef::Kaneo(account)) =
        Implementation.account_for(shared, &linked.tracker)
    else {
        if super::implementation::refused(shared, reference.organization.as_str()) {
            tracing::warn!(
                "the linked issue's Kaneo server failed the spec check, so it stays open"
            );
            return Ok(IssueCloseOut::Failed);
        }
        super::super::feed::notice(
            shared,
            None,
            IntegrationsNotice::KaneoCloseOutSkipped {
                organization: reference.organization.clone(),
            },
        );
        return Err(UnconnectedTracker::Kaneo);
    };
    Ok(close(shared, account, reference.issue.as_str())
        .await
        .unwrap_or_else(|failure| {
            tracing::warn!(%failure, "couldn't complete the linked Kaneo issue");
            IssueCloseOut::Failed
        }))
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
    let columns: Vec<ensemblr_kaneo::model::Column> = call::request(
        shared,
        account,
        "GET",
        &format!("/column/{}", call::segment(&task.project_id)),
        None,
    )
    .await?;
    if task.status == "archived"
        || columns
            .iter()
            .any(|c| (c.id == task.status || c.slug == task.status) && c.is_final)
    {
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
