//! The phase 17 cutover calls.

use std::path::PathBuf;

use ensemblr_core::cutover::{CutoverFingerprint, CutoverPlan};
use ensemblr_protocol::CutoverOffer;
use ensemblr_protocol::{CutoverRequest, CutoverResponse, Request, Response};

use crate::{Client, ClientError};

impl Client {
    /// Claims the automatic review for this local connection, if available.
    ///
    /// # Errors
    ///
    /// The request failed or returned an unexpected answer.
    pub async fn claim_cutover_review(&self) -> Result<Option<CutoverOffer>, ClientError> {
        match self
            .request(Request::Cutover(CutoverRequest::Claim))
            .await?
        {
            Response::Cutover(CutoverResponse::Offer { offer }) => Ok(offer),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Takes an automatic offer, reporting only whether a claim was made.
    ///
    /// # Errors
    ///
    /// The daemon could not answer the claim.
    pub async fn take_cutover_review_pending(&self) -> Result<bool, ClientError> {
        let connection = self.connection().await?;
        if !connection.take_cutover_review_pending() {
            return Ok(false);
        }
        self.claim_cutover_review()
            .await
            .map(|offer| offer.is_some())
    }

    /// Acknowledges that this connection opened its claimed review.
    ///
    /// # Errors
    ///
    /// The daemon could not answer.
    pub async fn acknowledge_cutover_review(&self) -> Result<(), ClientError> {
        self.done(Request::Cutover(CutoverRequest::Acknowledge))
            .await
    }

    /// Permanently declines automatic offers while leaving manual cutover available.
    ///
    /// # Errors
    ///
    /// The daemon is unavailable or could not record the decision.
    pub async fn decline_cutover_review(&self) -> Result<(), ClientError> {
        self.done(Request::Cutover(CutoverRequest::Decline)).await
    }

    /// Asks which root to confirm, or reviews the explicitly confirmed root.
    ///
    /// # Errors
    ///
    /// The request failed or returned an unexpected answer.
    pub async fn review_cutover(
        &self,
        confirmed_root: Option<PathBuf>,
    ) -> Result<CutoverResponse, ClientError> {
        self.review_request(CutoverRequest::Review { confirmed_root })
            .await
    }

    /// Applies the reviewed fingerprint for the explicitly confirmed root.
    ///
    /// # Errors
    ///
    /// The request failed, including a stale review.
    pub async fn apply_cutover_review(
        &self,
        confirmed_root: PathBuf,
        fingerprint: CutoverFingerprint,
    ) -> Result<CutoverResponse, ClientError> {
        self.review_request(CutoverRequest::ApplyReview {
            confirmed_root,
            fingerprint,
        })
        .await
    }

    /// Requests an answer from the cutover operation named by `request`.
    async fn review_request(
        &self,
        request: CutoverRequest,
    ) -> Result<CutoverResponse, ClientError> {
        match self.request(Request::Cutover(request)).await? {
            Response::Cutover(response) => Ok(response),
            _ => Err(ClientError::Unexpected),
        }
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
