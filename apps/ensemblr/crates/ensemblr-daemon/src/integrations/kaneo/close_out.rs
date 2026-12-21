//! Close-out alone may select a final column after a merge.
use super::{Arc, Failure, Implementation, KaneoAccountId, Shared, cache, call, changed, reads};
use crate::integrations::tracker::TrackerAccounts as _;
use ensemblr_core::{
    Tracker,
    integrations::{KaneoColumn, KaneoStates},
    review::merge::{IssueCloseOut, LinkedIssue},
};
use ensemblr_protocol::IntegrationsNotice;
/// Completes `linked` through `shared`, leaving a final issue alone and reporting absent accounts.
pub(super) async fn complete(shared: &Arc<Shared>, linked: &LinkedIssue) -> IssueCloseOut {
    let Tracker::Kaneo(reference) = &linked.tracker else {
        return IssueCloseOut::Failed;
    };
    let Some(ensemblr_core::integrations::TrackerAccountRef::Kaneo(account)) =
        Implementation.account_for(shared, &linked.tracker)
    else {
        super::super::feed::notice(
            shared,
            None,
            IntegrationsNotice::KaneoCloseOutSkipped {
                organization: reference.organization.clone(),
            },
        );
        return IssueCloseOut::Failed;
    };
    close(shared, account, reference.issue.as_str())
        .await
        .unwrap_or(IssueCloseOut::Failed)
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
