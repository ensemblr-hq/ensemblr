//! GitHub and GitLab issues in the Issues view (ADR 0314). A picture of one is
//! no request here: read it as `BlobPlace::ForgeAsset` with
//! [`Client::stat_blob`] and [`Client::read_blob_all`].

use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::ContainerId;
use ensemblr_protocol::{
    ForgeIssueDetail, ForgeIssueList, ForgeIssueOutcome, ForgeIssuePatch, ForgeListing,
    IntegrationsRequest, IntegrationsResponse,
};

use crate::client::Client;
use crate::error::ClientError;

/// What became of an edit of a GitHub or GitLab issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeIssueSaved {
    /// Whether all, some or none of it was saved.
    pub outcome: ForgeIssueOutcome,
    /// The issue as the forge has it now.
    pub detail: ForgeIssueDetail,
}

/// Extracts the issues from `response`.
///
/// # Errors
///
/// Unexpected when the daemon answers with another response variant.
fn list(response: IntegrationsResponse) -> Result<ForgeIssueList, ClientError> {
    match response {
        IntegrationsResponse::ForgeIssues { list } => Ok(list),
        _ => Err(ClientError::Unexpected),
    }
}

/// Unwraps the listing from `response`.
///
/// # Errors
///
/// Unexpected when the daemon answers with another response variant.
fn listing(response: IntegrationsResponse) -> Result<ForgeListing, ClientError> {
    match response {
        IntegrationsResponse::ForgeListing { listing } => Ok(listing),
        _ => Err(ClientError::Unexpected),
    }
}

impl Client {
    /// Lists the open issues of every repository of the Environment's
    /// Projects, waiting briefly for what is still being read. With `force`
    /// every repository is read now.
    ///
    /// # Errors
    ///
    /// The request's; a repository that fails is in the list's `sources`.
    pub async fn forge_issues(&self, force: bool) -> Result<ForgeListing, ClientError> {
        let request = IntegrationsRequest::ForgeIssues { force, seen: None };
        listing(self.integrations(request).await?)
    }

    /// Follows the list that carried the revision `seen`: answers once the
    /// lists differ from it, or says they are unchanged after the daemon's
    /// longer wait. Nothing is read anew.
    ///
    /// # Errors
    ///
    /// The request's; a repository that fails is in the list's `sources`.
    pub async fn forge_issues_since(&self, seen: u64) -> Result<ForgeListing, ClientError> {
        let request = IntegrationsRequest::ForgeIssues {
            force: false,
            seen: Some(seen),
        };
        listing(self.integrations(request).await?)
    }

    /// Searches those repositories for `term`, closed issues included: one
    /// `forge`'s, one `repository`'s by its container id, or all.
    ///
    /// # Errors
    ///
    /// The request's; a repository that fails is in the list's `sources`.
    pub async fn search_forge_issues(
        &self,
        term: &str,
        forge: Option<Forge>,
        repository: Option<ContainerId>,
    ) -> Result<ForgeIssueList, ClientError> {
        list(
            self.integrations(IntegrationsRequest::SearchForgeIssues {
                term: term.to_owned(),
                forge,
                repository,
            })
            .await?,
        )
    }

    /// Reads the issue whose page is `url`, in full.
    ///
    /// # Errors
    ///
    /// `forge_issue` with why it couldn't be read.
    pub async fn forge_issue(&self, url: &str) -> Result<ForgeIssueDetail, ClientError> {
        match self
            .integrations(IntegrationsRequest::ForgeIssue {
                url: url.to_owned(),
            })
            .await?
        {
            IntegrationsResponse::ForgeIssue { detail } => Ok(*detail),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Writes `patch` to the issue whose page is `url`, if it still has `id`
    /// and `viewer` is still who is signed in.
    ///
    /// # Errors
    ///
    /// `forge_issue` with why nothing was written.
    pub async fn update_forge_issue(
        &self,
        url: &str,
        id: Option<String>,
        viewer: Option<String>,
        patch: ForgeIssuePatch,
    ) -> Result<ForgeIssueSaved, ClientError> {
        match self
            .integrations(IntegrationsRequest::UpdateForgeIssue {
                url: url.to_owned(),
                id,
                viewer,
                patch,
            })
            .await?
        {
            IntegrationsResponse::ForgeIssueUpdated { outcome, detail } => Ok(ForgeIssueSaved {
                outcome,
                detail: *detail,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }
}
