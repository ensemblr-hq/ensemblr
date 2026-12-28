//! Close-out alone may select a final column after a merge.
use super::{Arc, Failure, KaneoAccountId, Shared, cache, call, changed, reads};
use crate::integrations::closing::reason_of;
use ensemblr_core::{
    Tracker,
    integrations::{KaneoColumn, KaneoIssueRef, KaneoStates},
    review::closing::ClosingReason,
    review::merge::{IssueCloseOut, LinkedIssue, UnconnectedTracker},
};
use ensemblr_kaneo::model::{Column, Task};
use ensemblr_protocol::IntegrationsNotice;
/// Completes `linked` through `shared`, leaving a final issue alone and
/// reporting absent accounts.
///
/// # Errors
///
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
    match account_of(shared, reference) {
        Ok(account) => Ok(close(shared, account, reference.issue.as_str())
            .await
            .unwrap_or_else(|failure| {
                tracing::warn!(%failure, "couldn't complete the linked Kaneo issue");
                IssueCloseOut::Failed
            })),
        Err(ClosingReason::NotConnected) => {
            super::super::feed::notice(
                shared,
                None,
                IntegrationsNotice::KaneoCloseOutSkipped {
                    organization: reference.organization.clone(),
                },
            );
            Err(UnconnectedTracker::Kaneo)
        }
        Err(_) => Ok(IssueCloseOut::Failed),
    }
}

/// Completes `issue`, which a closing line names and a plan just found open:
/// one write of the first final column among those the cache holds for its
/// project, with nothing read again, which spares Kaneo's request window.
///
/// # Errors
///
/// Why it stays open.
pub(super) async fn finish(
    shared: &Arc<Shared>,
    issue: &LinkedIssue,
) -> Result<IssueCloseOut, ClosingReason> {
    let Tracker::Kaneo(reference) = &issue.tracker else {
        return Err(ClosingReason::Unknown);
    };
    let account = account_of(shared, reference)?;
    let write = async {
        let mut columns = cache::tables(shared, account)?.columns;
        columns.retain(|column| column.project_id == reference.project.as_str());
        move_to_final(shared, account, reference.issue.as_str(), &columns).await
    };
    write.await.map_err(|failure| {
        tracing::warn!(%failure, issue = %reference.key, "couldn't complete a Kaneo issue");
        reason_of(&failure)
    })
}

/// Returns the account of `shared` that writes to `reference`'s organization.
///
/// # Errors
///
/// [`ClosingReason::NotConnected`] with none, or more than one, and why the
/// accounts couldn't answer otherwise.
fn account_of(shared: &Shared, reference: &KaneoIssueRef) -> Result<KaneoAccountId, ClosingReason> {
    match super::implementation::account_in(shared, reference.organization.as_str()) {
        Ok(Some(account)) => Ok(account),
        Ok(None) => {
            tracing::warn!(issue = %reference.key, "no one Kaneo account here has an issue's organization");
            Err(ClosingReason::NotConnected)
        }
        Err(failure) => {
            tracing::warn!(%failure, "couldn't pick a Kaneo account, so an issue stays open");
            Err(reason_of(&failure))
        }
    }
}

/// Returns whether `task` is completed or canceled, as the Backlog counts it:
/// by the slug and the final mark of its project's column among `columns`.
pub(super) fn finished(task: &Task, columns: &[Column]) -> bool {
    let column = columns.iter().find(|column| {
        column.project_id == task.project_id
            && (column.id == task.status || column.slug == task.status)
    });
    KaneoStates::state(
        column.map_or(task.status.as_str(), |column| column.slug.as_str()),
        column.is_some_and(|column| column.is_final),
    )
    .is_terminal()
}

/// Reads task `id` as `account` in `shared` and moves it to its project's first
/// final column, unless it is done already.
///
/// # Errors
///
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
    move_to_final(shared, account, &task.id, &columns).await
}

/// Moves task `id` as `account` in `shared` to the first final column among
/// `columns`, its project's.
///
/// # Errors
///
/// [`Failure::Unsupported`] with no final column, or the edit's failure.
async fn move_to_final(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    id: &str,
    columns: &[Column],
) -> Result<IssueCloseOut, Failure> {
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
    let completed: Task = call::request(
        shared,
        account,
        "PATCH",
        &format!("/task/{}", call::segment(id)),
        Some(serde_json::json!({"status":target.slug})),
    )
    .await?;
    cache::upsert(shared, account, &completed)?;
    changed(shared);
    Ok(IssueCloseOut::Closed)
}
