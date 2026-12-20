//! Linear's implementation wraps its existing account, cache and API modules.
use crate::control::ops::workspace::linear::{Change, Issue, NewIssue, Trouble};
use crate::integrations::tracker::{
    AccountInfo, Answer, IssueDetail, IssueFilter, IssueMetadata, Merged, ReadDepth,
    TrackerAccounts,
};
use crate::review::merge::{Closing, LinkedIssueCloser};
use crate::shared::Shared;
use ensemblr_core::integrations::{IssueCapabilities, TrackerAccountRef};
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::setup::{CheckProblem, CheckState};
use ensemblr_core::{SessionId, Tracker};
use ensemblr_policy::brief::BriefFacts;
use ensemblr_protocol::{
    Failure, IntegrationsResponse, IssueComment, IssueScope, Response, SourceFreshness,
    TrackerFilter,
};
use std::sync::Arc;

/// Linear's account implementation; all state remains in the existing modules.
#[derive(Debug)]
pub(crate) struct Implementation;

impl TrackerAccounts for Implementation {
    /// Lists the local accounts in `shared`.
    fn accounts(&self, shared: &Shared) -> Vec<AccountInfo> {
        super::accounts(shared)
            .into_iter()
            .map(|account| AccountInfo {
                account: TrackerAccountRef::Linear(account.id),
                local_id: account.id.to_string(),
                owner: ensemblr_core::integrations::IssueOwner {
                    id: account.organization.to_string(),
                    name: account.organization_name,
                },
                viewer: ensemblr_core::integrations::Person {
                    id: account.viewer_id,
                    name: account.viewer_name,
                },
                state: account.state,
                capabilities: self.capabilities(),
            })
            .collect()
    }
    /// Resolves `issue` in `shared`, refusing ambiguous or unavailable accounts.
    fn account_for(&self, shared: &Shared, issue: &Tracker) -> Option<TrackerAccountRef> {
        let Tracker::Linear(reference) = issue else {
            return None;
        };
        super::accounts::by_organization(shared, &reference.organization)
            .filter(|row| !row.reconnect)
            .map(|row| TrackerAccountRef::Linear(row.id))
    }
    /// Refreshes `scope` in `shared`, honoring `force`; returns source freshness.
    fn refresh<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        scope: IssueScope,
        force: bool,
    ) -> Answer<'a, Vec<SourceFreshness>> {
        Box::pin(async move {
            let ids: Vec<_> = super::accounts::all(shared)
                .into_iter()
                .filter(|row| !row.reconnect)
                .map(|row| row.id)
                .collect();
            super::sync::each(shared, &ids, scope, force).await;
            super::freshness(shared)
        })
    }
    /// Returns source freshness for `shared` without network access.
    fn freshness(&self, shared: &Shared) -> Vec<SourceFreshness> {
        super::freshness(shared)
    }
    /// Reads `filter` in `shared`, optionally refreshing and suppressing notices with `quiet`.
    fn issues<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        filter: &'a IssueFilter,
        refresh: Option<bool>,
        quiet: bool,
    ) -> Answer<'a, Result<Merged, Failure>> {
        Box::pin(async move {
            if filter.control {
                return control_list(shared, filter, None, refresh.unwrap_or(false)).await;
            }
            merged(super::reads::issues(shared, &linear_filter(filter), refresh, quiet).await?)
        })
    }
    /// Reads `id` through `account` in `shared` at `depth`; returns the issue or a typed failure.
    /// Lookup treats invalid ids as misses so another account may resolve them; Detail retains its reader's classification.
    fn issue<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: Option<TrackerAccountRef>,
        id: &'a str,
        depth: ReadDepth,
    ) -> Answer<'a, Result<IssueDetail, Failure>> {
        Box::pin(async move {
            if depth == ReadDepth::Lookup
                && let Some(account) = account
            {
                let account = linear_id(account)?;
                let found = super::reads::lookup(shared, account, id)
                    .await
                    .map_err(|problem| {
                        let problem = match problem {
                            super::problem::Problem::Invalid => super::problem::Problem::NotFound,
                            other => other,
                        };
                        problem.failure(account, id)
                    })?;
                return Ok(IssueDetail {
                    wire: None,
                    control: super::port::issue(shared, &account.to_string(), &found, None),
                });
            }
            let (row, found) =
                super::reads::resolve(shared, account.map(linear_id).transpose()?, id).await?;
            let names = super::cache::metadata(shared, row.id).map(|(tables, _)| tables);
            Ok(IssueDetail {
                wire: Some(super::reads::detail(shared, &row, &found)),
                control: super::port::issue(shared, &row.id.to_string(), &found, names.as_ref()),
            })
        })
    }
    /// Searches `term` using `filter` in `shared`; returns merged rows and notices or a failure.
    fn search<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        term: &'a str,
        filter: &'a IssueFilter,
    ) -> Answer<'a, Result<Merged, Failure>> {
        Box::pin(async move {
            if filter.control {
                return control_list(shared, filter, Some(term), false).await;
            }
            let response = super::reads::search(
                shared,
                term,
                filter.account.map(linear_id).transpose()?,
                filter
                    .container
                    .as_ref()
                    .map(ensemblr_core::integrations::LinearTeamId::new)
                    .as_ref(),
                filter.scope == IssueScope::Started,
            )
            .await?;
            merged(response)
        })
    }
    /// Reads metadata for `account` in `shared`, honoring `force`; returns tables or a failure.
    fn metadata<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        force: bool,
    ) -> Answer<'a, Result<IssueMetadata, Failure>> {
        Box::pin(async move {
            let id = linear_id(account)?;
            match super::reads::metadata(shared, linear_id(account)?, force).await? {
                Response::Integrations(IntegrationsResponse::IssueMetadata { metadata }) => {
                    let tables = super::reads::tables(shared, linear_id(account)?)
                        .await
                        .map_err(|problem| problem.failure(id, ""))?;
                    Ok(IssueMetadata {
                        wire: Some(metadata),
                        control: super::port::metadata(&tables),
                    })
                }
                _ => Err(Failure::Unsupported),
            }
        })
    }
    /// Reads paged comments for `id` through `account` in `shared`; returns comments or a failure.
    fn comments<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
    ) -> Answer<'a, Result<Vec<IssueComment>, Failure>> {
        Box::pin(async move {
            let (row, found) = super::reads::resolve(shared, Some(linear_id(account)?), id).await?;
            Ok(super::reads::detail(shared, &row, &found).comments)
        })
    }
    /// Fetches `url` through `account` in `shared`; returns a local asset or a failure.
    fn asset<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        url: &'a str,
    ) -> Answer<'a, Result<std::path::PathBuf, Failure>> {
        Box::pin(async move {
            match super::assets::fetch(shared, linear_id(account)?, url).await? {
                Response::Integrations(IntegrationsResponse::AssetFile { path }) => Ok(path),
                _ => Err(Failure::Unsupported),
            }
        })
    }
    /// Posts `body` to `id` through `account` in `shared`; returns its id or a typed refusal.
    fn comment<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        body: &'a str,
    ) -> Answer<'a, Result<String, Trouble>> {
        Box::pin(async move {
            super::port::Daemon::comment(
                shared,
                &linear_id(account)
                    .map_err(|_| Trouble::NotConnected)?
                    .to_string(),
                id,
                body,
            )
            .await
        })
    }
    /// Creates `new` through `account` in `shared`; returns the issue or a typed refusal.
    fn create<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        new: &'a NewIssue,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        Box::pin(async move {
            super::port::Daemon::create(
                shared,
                &linear_id(account)
                    .map_err(|_| Trouble::NotConnected)?
                    .to_string(),
                new,
            )
            .await
        })
    }
    /// Applies `change` to `id` through `account` in `shared`; returns the issue or a typed refusal.
    fn update<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        change: &'a Change,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        Box::pin(async move {
            super::port::Daemon::update(
                shared,
                &linear_id(account)
                    .map_err(|_| Trouble::NotConnected)?
                    .to_string(),
                id,
                change,
            )
            .await
        })
    }
    /// Completes `issue` in `shared`, leaving completed and canceled issues alone.
    fn close_out<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a> {
        super::Closer.complete(shared, issue)
    }
    /// Builds the directive from `shared`'s cache for `session` and `facts`, appending to `preamble`.
    fn directive(
        &self,
        shared: &Shared,
        session: SessionId,
        facts: &BriefFacts<'_>,
        preamble: Option<String>,
    ) -> Option<String> {
        super::directive(shared, session, facts, preamble)
    }
    /// Returns advisory Setup problems from `shared`; never blocks Setup.
    fn check(&self, shared: &Shared) -> Vec<CheckProblem> {
        match super::check(shared) {
            CheckState::Warning(problem) => vec![problem],
            _ => Vec::new(),
        }
    }
    /// Returns the implementation's supported operations and controls.
    fn capabilities(&self) -> IssueCapabilities {
        IssueCapabilities {
            label_filter: true,
            assignee_filter: true,
            search: true,
            create: true,
            update_state: true,
            container_filter: true,
            update_assignee: true,
            update_priority: true,
            comments: true,
            assets: true,
        }
    }
}

/// Returns the Linear id held by the local `account` reference.
///
/// # Errors
/// Returns Unsupported for a Kaneo account.
fn linear_id(
    account: TrackerAccountRef,
) -> Result<ensemblr_core::integrations::LinearAccountId, Failure> {
    match account {
        TrackerAccountRef::Linear(id) => Ok(id),
        TrackerAccountRef::Kaneo(_) => Err(Failure::Unsupported),
    }
}

/// Converts the neutral `filter` into Linear's existing cache selection.
fn linear_filter(filter: &IssueFilter) -> TrackerFilter {
    TrackerFilter {
        account: filter.account,
        team: filter.container.clone(),
        scope: filter.scope,
    }
}

/// Converts the legacy list `response` into merged rows and notices.
///
/// # Errors
/// Returns Unsupported if the wrapped reader returns a different response kind.
fn merged(response: Response) -> Result<Merged, Failure> {
    match response {
        Response::Integrations(IntegrationsResponse::Issues { issues, narrowed }) => Ok(Merged {
            rows: issues,
            control_rows: Vec::new(),
            notices: narrowed,
        }),
        _ => Err(Failure::Unsupported),
    }
}

/// Reads raw control rows for `filter` and optional `query` from `shared`, honoring `refresh`.
///
/// # Errors
/// Returns the implementation's typed read failure.
async fn control_list(
    shared: &Arc<Shared>,
    filter: &IssueFilter,
    query: Option<&str>,
    refresh: bool,
) -> Result<Merged, Failure> {
    let mut rows = Vec::new();
    let accounts = match filter.account {
        None => super::port::Daemon::accounts(shared),
        Some(id) => vec![linear_id(id)?.to_string()],
    };
    for id in accounts {
        rows.extend(
            super::port::Daemon::issues(shared, &id, query, filter.container.as_deref(), refresh)
                .await
                .map_err(|problem| control_failure(problem, &id))?,
        );
    }
    Ok(Merged {
        rows: Vec::new(),
        control_rows: rows,
        notices: Vec::new(),
    })
}

/// Preserves the control read `problem` for local account `id` at the seam boundary.
fn control_failure(problem: Trouble, id: &str) -> Failure {
    use super::problem::Problem;
    let problem = match problem {
        Trouble::NotConnected => Problem::NotConnected,
        Trouble::NotFound => Problem::NotFound,
        Trouble::PermissionDenied => Problem::PermissionDenied,
        Trouble::Network => Problem::Unreachable,
        Trouble::InvalidRequest => Problem::Invalid,
        Trouble::RateLimited { retry_after_s } => Problem::RateLimited {
            reset_at_ms: retry_after_s
                .and_then(|seconds| i64::try_from(seconds).ok())
                .and_then(|seconds| super::now_ms().checked_add(seconds.saturating_mul(1000))),
        },
    };
    id.parse()
        .map_or(Failure::Internal, |account| problem.failure(account, ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks every advertised Linear capability; takes no inputs and returns nothing.
    #[test]
    fn linear_supports_every_capability() {
        let encoded = serde_json::to_value(Implementation.capabilities()).unwrap();
        let fields = encoded.as_object().unwrap();
        assert_eq!(fields.len(), 10);
        assert!(fields.values().all(|value| value == true));
    }
}
