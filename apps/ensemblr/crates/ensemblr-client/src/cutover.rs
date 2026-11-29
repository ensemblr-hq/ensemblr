//! The phase 17 cutover calls.

use ensemblr_core::cutover::{CutoverFingerprint, CutoverPlan};
use ensemblr_protocol::{CutoverRequest, CutoverResponse, Request, Response};

use crate::{Client, ClientError};

impl Client {
    /// Takes this connection's one-time desktop offer, if any. Closing
    /// the review leaves it available through the manual cutover command.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon cannot be reached.
    pub async fn take_cutover_review_pending(&self) -> Result<bool, ClientError> {
        Ok(self.connection().await?.take_cutover_review_pending())
    }

    /// Scans the legacy Release installation without writing it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon cannot be reached or refuses.
    pub async fn cutover_dry_run(&self) -> Result<CutoverPlan, ClientError> {
        match self
            .request(Request::Cutover(CutoverRequest::DryRun))
            .await?
        {
            Response::Cutover(CutoverResponse::Plan { plan }) => Ok(plan),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Applies the freshly rescanned plan only if `fingerprint` still
    /// matches what the user reviewed.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon cannot be reached, the plan is
    /// stale or apply fails.
    pub async fn apply_cutover(
        &self,
        fingerprint: CutoverFingerprint,
    ) -> Result<CutoverResponse, ClientError> {
        let request = Request::Cutover(CutoverRequest::Apply { fingerprint });
        match self.request(request).await? {
            Response::Cutover(response @ CutoverResponse::Applied { .. }) => Ok(response),
            _ => Err(ClientError::Unexpected),
        }
    }
}
