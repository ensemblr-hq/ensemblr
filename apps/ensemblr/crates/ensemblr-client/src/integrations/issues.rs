//! Issue reads and edits through the Tracker account seam.
use crate::client::Client;
use crate::error::ClientError;
use ensemblr_core::integrations::{LinearIssueId, TrackerAccountRef, TrackerIssue};
use ensemblr_protocol::{
    AccountFailure, IntegrationsRequest, IntegrationsResponse, IssueDetail, IssueMetadata,
    IssuePatch, TrackerFilter,
};
use std::path::PathBuf;
/// Linear issues merged across accounts, and the accounts left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinearList {
    /// The issues.
    pub issues: Vec<TrackerIssue>,
    /// The accounts left out, and why.
    pub narrowed: Vec<AccountFailure>,
}

/// Extracts the issue list from `response`, or returns an unexpected-response error.
/// # Errors
/// Returns Unexpected when the daemon answers with another response variant.
fn list(response: IntegrationsResponse) -> Result<LinearList, ClientError> {
    match response {
        IntegrationsResponse::Issues { issues, narrowed } => Ok(LinearList { issues, narrowed }),
        _ => Err(ClientError::Unexpected),
    }
}

/// Extracts the full issue from `response`, or returns an unexpected-response error.
/// # Errors
/// Returns Unexpected when the daemon answers with another response variant.
fn detail(response: IntegrationsResponse) -> Result<IssueDetail, ClientError> {
    match response {
        IntegrationsResponse::Issue { detail } => Ok(*detail),
        _ => Err(ClientError::Unexpected),
    }
}

impl Client {
    /// The Issues view's list, merged across accounts.
    ///
    /// # Errors
    ///
    /// `linear_not_connected`, `unknown_linear_account`.
    pub async fn linear_issues(&self, filter: TrackerFilter) -> Result<LinearList, ClientError> {
        self.read_linear_issues(filter, false, false).await
    }

    /// Reads the selected Linear scope without posting narrowed notices.
    ///
    /// # Errors
    ///
    /// Returns the account failure reported by the daemon.
    pub async fn linear_issues_quiet(
        &self,
        filter: TrackerFilter,
    ) -> Result<LinearList, ClientError> {
        self.read_linear_issues(filter, false, true).await
    }

    /// The same list, synced from Linear first though the cache is fresh.
    ///
    /// # Errors
    ///
    /// `linear_not_connected`, `unknown_linear_account`.
    pub async fn linear_issues_synced(
        &self,
        filter: TrackerFilter,
    ) -> Result<LinearList, ClientError> {
        self.read_linear_issues(filter, true, false).await
    }

    /// Returns cached issues matching `filter`, with any narrowed account
    /// failures, without refreshing Linear or posting notices.
    ///
    /// # Errors
    ///
    /// `linear_not_connected`, `unknown_linear_account`.
    pub async fn linear_issues_cached(
        &self,
        filter: TrackerFilter,
    ) -> Result<LinearList, ClientError> {
        list(
            self.integrations(IntegrationsRequest::IssuesCached {
                account: None,
                filter,
            })
            .await?,
        )
    }

    /// Reads `filter`, optionally forcing a full sync or suppressing feed
    /// notices. Returns the list with any narrowed account failures.
    async fn read_linear_issues(
        &self,
        filter: TrackerFilter,
        force: bool,
        quiet: bool,
    ) -> Result<LinearList, ClientError> {
        list(
            self.integrations(IntegrationsRequest::Issues {
                account: None,
                filter,
                force,
                quiet,
            })
            .await?,
        )
    }

    /// Searches Linear; `started` takes in started issues too.
    ///
    /// # Errors
    ///
    /// `linear_not_connected`, `unknown_linear_account`.
    pub async fn linear_search(
        &self,
        phrase: &str,
        account: Option<TrackerAccountRef>,
        team: Option<ensemblr_core::integrations::ContainerId>,
        started: bool,
    ) -> Result<LinearList, ClientError> {
        list(
            self.integrations(IntegrationsRequest::SearchIssues {
                term: phrase.to_owned(),
                account,
                team,
                started,
            })
            .await?,
        )
    }

    /// One issue in full, by id or identifier; ambiguous across accounts
    /// is refused unless `account` names one.
    ///
    /// # Errors
    ///
    /// `linear_ambiguous_account`, `linear_not_found`, and the rest.
    pub async fn linear_issue(
        &self,
        account: Option<TrackerAccountRef>,
        issue: &str,
    ) -> Result<IssueDetail, ClientError> {
        detail(
            self.integrations(IntegrationsRequest::Issue {
                account,
                issue: issue.to_owned(),
            })
            .await?,
        )
    }

    /// An account's teams, states, users, projects and labels.
    ///
    /// # Errors
    ///
    /// `unknown_linear_account`, and Linear's.
    pub async fn linear_metadata(
        &self,
        account: impl Into<TrackerAccountRef>,
    ) -> Result<IssueMetadata, ClientError> {
        self.linear_metadata_with_refresh(account, false).await
    }

    /// Returns an account's teams, states, users, projects and labels.
    /// With `force`, fetches the tables even if the cache is fresh.
    ///
    /// # Errors
    ///
    /// Returns the account or Linear failure reported by the daemon.
    pub async fn linear_metadata_with_refresh(
        &self,
        account: impl Into<TrackerAccountRef>,
        force: bool,
    ) -> Result<IssueMetadata, ClientError> {
        match self
            .integrations(IntegrationsRequest::IssueMetadata {
                account: Some(account.into()),
                force,
            })
            .await?
        {
            IntegrationsResponse::IssueMetadata { metadata } => Ok(metadata),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The user's edit of an issue: it as it is now.
    ///
    /// # Errors
    ///
    /// Linear's.
    pub async fn linear_update_issue(
        &self,
        account: impl Into<TrackerAccountRef>,
        issue: LinearIssueId,
        patch: IssuePatch,
    ) -> Result<IssueDetail, ClientError> {
        detail(
            self.integrations(IntegrationsRequest::UpdateIssue {
                account: Some(account.into()),
                issue,
                patch,
            })
            .await?,
        )
    }

    /// An issue's image, fetched by the daemon: where it keeps it.
    ///
    /// # Errors
    ///
    /// `linear_asset_host_refused`, and Linear's.
    pub async fn linear_asset(
        &self,
        account: impl Into<TrackerAccountRef>,
        url: &str,
    ) -> Result<PathBuf, ClientError> {
        match self
            .integrations(IntegrationsRequest::IssueAsset {
                account: Some(account.into()),
                url: url.to_owned(),
            })
            .await?
        {
            IntegrationsResponse::AssetFile { path } => Ok(path),
            _ => Err(ClientError::Unexpected),
        }
    }
}
