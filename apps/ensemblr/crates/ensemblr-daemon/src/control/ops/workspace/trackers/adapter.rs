//! Adapts the account seam to the control operations' stable reply shapes.
use super::{Change, Issue, Metadata, NewIssue, Parent, Trouble};
use crate::integrations::tracker::{IssueFilter, ReadDepth, TrackerAccounts};
use crate::shared::Shared;
use ensemblr_core::integrations::TrackerAccountRef;
use ensemblr_core::{Tracker, integrations::LinearIssueRef};
use ensemblr_protocol::{Failure, IntegrationsFailure, TrackerAccountState};
use std::sync::Arc;

/// The selected seam implementation, retaining the control calls' local id spelling.
#[derive(Debug)]
pub(crate) struct Backend(
    pub(crate) Arc<dyn TrackerAccounts>,
    pub(crate) bool,
    pub(crate) Option<String>,
);

impl Backend {
    /// Returns numbering projects for the selected organization in `shared` and local `account`.
    /// Returns no restriction for Linear and the in-memory test account seam.
    ///
    /// # Errors
    /// Returns the account or organization refusal.
    fn projects(
        &self,
        shared: &Shared,
        account: &str,
    ) -> Result<Option<std::collections::HashSet<String>>, Trouble> {
        match (self.account(shared, account)?, self.2.as_deref()) {
            (TrackerAccountRef::Kaneo(account), Some(org)) => {
                #[cfg(test)]
                if crate::integrations::kaneo::accounts::get(shared, account).is_err() {
                    return Ok(None);
                }
                crate::integrations::kaneo::control::projects(shared, account, org)
                    .map(Some)
                    .map_err(|failure| trouble(&failure))
            }
            _ => Ok(None),
        }
    }
    /// Gives a rate-limited `result` of `account` that names no interval the
    /// time the account's pacer in `shared` still has to wait, when it knows
    /// one.
    ///
    /// # Errors
    /// Returns the refusal in `result`.
    async fn timed<T>(
        &self,
        shared: &Shared,
        account: &str,
        result: Result<T, Trouble>,
    ) -> Result<T, Trouble> {
        if let Err(Trouble::RateLimited {
            retry_after_s: None,
        }) = result
            && let Ok(TrackerAccountRef::Kaneo(id)) = self.account(shared, account)
        {
            let lane = crate::integrations::kaneo::call::lane(shared, id);
            let wait = lane.lock().await.wait(tokio::time::Instant::now());
            return Err(Trouble::RateLimited {
                retry_after_s: wait.map(|wait| wait.as_secs() + u64::from(wait.subsec_nanos() > 0)),
            });
        }
        result
    }
    /// Lists connected local account spellings from `shared`.
    pub(crate) fn accounts(&self, shared: &Shared) -> Vec<String> {
        self.0
            .accounts(shared)
            .into_iter()
            .filter(|a| {
                a.state == TrackerAccountState::Connected
                    && matches!(a.account, TrackerAccountRef::Kaneo(_)) == self.1
            })
            .map(|a| a.local_id)
            .collect()
    }
    /// Resolves `id` in `shared` to its typed local account reference.
    ///
    /// # Errors
    /// Returns `NotConnected` for an unknown account.
    fn account(&self, shared: &Shared, id: &str) -> Result<TrackerAccountRef, Trouble> {
        self.0
            .accounts(shared)
            .into_iter()
            .find(|a| a.local_id == id)
            .map(|a| a.account)
            .ok_or(Trouble::NotConnected)
    }
    /// Resolves `organization` in `shared` to its connected local spelling.
    pub(crate) fn account_for(&self, shared: &Shared, organization: &str) -> Option<String> {
        let tracker = Tracker::Linear(Box::new(LinearIssueRef {
            organization: ensemblr_core::integrations::LinearOrganizationId::new(organization),
            issue: ensemblr_core::integrations::LinearIssueId::new(""),
            identifier: String::new(),
            team: ensemblr_core::integrations::LinearTeamId::new(""),
        }));
        let found = self.0.account_for(shared, &tracker)?;
        self.0
            .accounts(shared)
            .into_iter()
            .find(|a| a.account == found)
            .map(|a| a.local_id)
    }
    /// Lists `account`'s control rows in `shared`, with optional `query`, `team` and `refresh`.
    /// A sync failure that keeps cached rows of this organization, as a paced
    /// account does, answers those rows; one that keeps none answers its own
    /// refusal.
    ///
    /// # Errors
    /// Returns the account or implementation\'s typed refusal.
    pub(crate) async fn issues(
        &self,
        shared: &Arc<Shared>,
        account: &str,
        query: Option<&str>,
        team: Option<&str>,
        refresh: bool,
    ) -> Result<Vec<Issue>, Trouble> {
        let filter = IssueFilter {
            account: Some(self.account(shared, account)?),
            container: team.map(str::to_owned),
            control: true,
            ..IssueFilter::default()
        };
        let result = match query {
            Some(query) => self.0.search(shared, query, &filter).await,
            None => self.0.issues(shared, &filter, Some(refresh), true).await,
        };
        let listed = result
            .and_then(|r| {
                let projects = self
                    .projects(shared, account)
                    .map_err(|_| Failure::Unsupported)?;
                let rows: Vec<_> = r
                    .control_rows
                    .into_iter()
                    .filter(|row| {
                        projects
                            .as_ref()
                            .is_none_or(|ids| ids.contains(&row.team_id))
                    })
                    .collect();
                if let Some(notice) = r.notices.first()
                    && rows.is_empty()
                {
                    return Err(Failure::Integrations(IntegrationsFailure::Tracker {
                        tracker: notice.problem,
                    }));
                }
                Ok(rows)
            })
            .map_err(|failure| trouble(&failure));
        self.timed(shared, account, listed).await
    }
    /// Reads `id` through `account` in `shared` at `depth`, retaining control
    /// fields; a missing issue is `None`.
    ///
    /// # Errors
    /// Returns the account or implementation's typed refusal.
    pub(crate) async fn read(
        &self,
        shared: &Arc<Shared>,
        account: &str,
        id: &str,
        depth: ReadDepth,
    ) -> Result<Option<Issue>, Trouble> {
        let found = self.find(shared, account, id, depth).await;
        self.timed(shared, account, found).await
    }
    /// Does [`Self::read`]'s lookup of `id` through `account` in `shared` at
    /// `depth`.
    ///
    /// # Errors
    /// Returns the account or implementation's typed refusal.
    async fn find(
        &self,
        shared: &Arc<Shared>,
        account: &str,
        id: &str,
        depth: ReadDepth,
    ) -> Result<Option<Issue>, Trouble> {
        let scoped = self.projects(shared, account)?.is_some();
        let selected = self.account(shared, account)?;
        let resolved = match (selected, self.2.as_deref()) {
            (TrackerAccountRef::Kaneo(account), Some(org)) if scoped => Some(
                crate::integrations::kaneo::control::issue(shared, account, org, id)
                    .await
                    .map_err(|failure| trouble(&failure))?,
            ),
            _ => None,
        };
        let id = resolved.as_deref().unwrap_or(id);
        match self
            .0
            .issue(shared, Some(self.account(shared, account)?), id, depth)
            .await
        {
            Ok(detail) => Ok(Some(detail.control)),
            Err(problem) => match trouble(&problem) {
                Trouble::NotFound => Ok(None),
                other => Err(other),
            },
        }
    }
    /// Reads the parent of the issue `id`, an id already resolved in
    /// `account`, through `shared`. Kaneo, which paces its requests, is asked
    /// for the task's relations alone.
    ///
    /// # Errors
    /// Returns the account or implementation's typed refusal; `NotFound` for
    /// an issue that isn't there, or from a Kaneo without task relations.
    pub(crate) async fn parent(
        &self,
        shared: &Arc<Shared>,
        account: &str,
        id: &str,
    ) -> Result<Option<Parent>, Trouble> {
        match self.account(shared, account)? {
            TrackerAccountRef::Kaneo(kaneo) if self.projects(shared, account)?.is_some() => {
                let found = crate::integrations::kaneo::control::parent(shared, kaneo, id)
                    .await
                    .map_err(|failure| trouble(&failure));
                self.timed(shared, account, found).await
            }
            _ => Ok(self
                .read(shared, account, id, ReadDepth::Detail)
                .await?
                .ok_or(Trouble::NotFound)?
                .parent),
        }
    }
    /// Reads `account`'s metadata from `shared`, including upstream truncation.
    ///
    /// # Errors
    /// Returns the account or implementation\'s typed refusal.
    pub(crate) async fn metadata(
        &self,
        shared: &Arc<Shared>,
        account: &str,
    ) -> Result<Metadata, Trouble> {
        let found = self.schema(shared, account).await;
        self.timed(shared, account, found).await
    }
    /// Does [`Self::metadata`]'s lookup for `account` in `shared`.
    ///
    /// # Errors
    /// Returns the account or implementation's typed refusal.
    async fn schema(&self, shared: &Arc<Shared>, account: &str) -> Result<Metadata, Trouble> {
        if let (TrackerAccountRef::Kaneo(id), Some(organization)) =
            (self.account(shared, account)?, self.2.as_deref())
            && self.projects(shared, account)?.is_some()
        {
            return crate::integrations::kaneo::control::metadata(shared, id, organization)
                .await
                .map(|m| m.control)
                .map_err(|failure| trouble(&failure));
        }
        self.0
            .metadata(shared, self.account(shared, account)?, false)
            .await
            .and_then(|m| {
                self.projects(shared, account)
                    .map_err(|_| Failure::Unsupported)?;
                Ok(m.control)
            })
            .map_err(|failure| trouble(&failure))
    }
    /// Posts `body` to `id` through `account` in `shared`, returning its comment id.
    ///
    /// # Errors
    /// Returns the account or implementation\'s typed refusal.
    pub(crate) async fn comment(
        &self,
        shared: &Arc<Shared>,
        account: &str,
        id: &str,
        body: &str,
    ) -> Result<String, Trouble> {
        let posted = self
            .0
            .comment(shared, self.account(shared, account)?, id, body)
            .await;
        self.timed(shared, account, posted).await
    }
    /// Creates `new` through `account` in `shared`, returning the issue.
    ///
    /// # Errors
    /// Returns the account or implementation\'s typed refusal.
    pub(crate) async fn create(
        &self,
        shared: &Arc<Shared>,
        account: &str,
        new: &NewIssue,
    ) -> Result<Issue, Trouble> {
        if self
            .projects(shared, account)?
            .as_ref()
            .is_some_and(|ids| !ids.contains(&new.team_id))
        {
            return Err(Trouble::InvalidRequest);
        }
        let default = if self.1 && new.state_id.is_none() {
            let metadata = self.metadata(shared, account).await?;
            let state = metadata
                .states
                .into_iter()
                .find(|state| {
                    state.team_id == new.team_id
                        && state
                            .kind
                            .as_deref()
                            .is_some_and(|kind| super::OPEN_TYPES.contains(&kind))
                })
                .ok_or(Trouble::InvalidRequest)?;
            Some(NewIssue {
                state_id: Some(state.id),
                ..new.clone()
            })
        } else {
            None
        };
        let new = default.as_ref().unwrap_or(new);
        let created = self
            .0
            .create(shared, self.account(shared, account)?, new)
            .await;
        self.timed(shared, account, created).await
    }
    /// Applies `change` to `id` through `account` in `shared`, returning the issue.
    ///
    /// # Errors
    /// Returns the account or implementation\'s typed refusal.
    pub(crate) async fn update(
        &self,
        shared: &Arc<Shared>,
        account: &str,
        id: &str,
        change: &Change,
    ) -> Result<Issue, Trouble> {
        let updated = self
            .0
            .update(shared, self.account(shared, account)?, id, change)
            .await;
        self.timed(shared, account, updated).await
    }
}

/// The whole seconds from now until `reset_at_ms` (ms since the epoch),
/// rounded up past it; `None` when the clock can't be read.
fn seconds_until(reset_at_ms: i64) -> Option<u64> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    let now = i64::try_from(now.as_millis()).ok()?;
    u64::try_from(reset_at_ms.saturating_sub(now).max(0) / 1000 + 1).ok()
}

/// Converts a seam read `failure` to the stable control refusal classification.
fn trouble(failure: &Failure) -> Trouble {
    match failure {
        Failure::Integrations(IntegrationsFailure::LinearNotFound { .. }) => Trouble::NotFound,
        Failure::Integrations(
            IntegrationsFailure::LinearNotConnected
            | IntegrationsFailure::LinearWaitingForFleet { .. }
            | IntegrationsFailure::LinearReconnectRequired { .. }
            | IntegrationsFailure::UnknownLinearAccount { .. },
        ) => Trouble::NotConnected,
        Failure::Integrations(IntegrationsFailure::LinearPermissionDenied) => {
            Trouble::PermissionDenied
        }
        Failure::Integrations(IntegrationsFailure::LinearInvalid { .. }) => Trouble::InvalidRequest,
        Failure::Integrations(IntegrationsFailure::LinearRateLimited { reset_at_ms }) => {
            Trouble::RateLimited {
                retry_after_s: reset_at_ms.and_then(seconds_until),
            }
        }
        Failure::Integrations(IntegrationsFailure::Tracker { tracker }) => match tracker {
            ensemblr_protocol::TrackerProblem::NotFound => Trouble::NotFound,
            ensemblr_protocol::TrackerProblem::ReconnectRequired => Trouble::NotConnected,
            ensemblr_protocol::TrackerProblem::PermissionDenied => Trouble::PermissionDenied,
            ensemblr_protocol::TrackerProblem::InvalidRequest => Trouble::InvalidRequest,
            ensemblr_protocol::TrackerProblem::SyncPaused => Trouble::RateLimited {
                retry_after_s: None,
            },
            ensemblr_protocol::TrackerProblem::RateLimited { reset_at_ms } => {
                Trouble::RateLimited {
                    retry_after_s: reset_at_ms.and_then(seconds_until),
                }
            }
            _ => Trouble::Network,
        },
        _ => Trouble::Network,
    }
}
