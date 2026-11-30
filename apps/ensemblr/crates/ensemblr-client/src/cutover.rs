//! The phase 17 cutover calls.

use std::path::PathBuf;

use ensemblr_core::cutover::CutoverFingerprint;
use ensemblr_protocol::CutoverClaim;
use ensemblr_protocol::{CutoverRequest, CutoverResponse, Request, Response};

use crate::{Client, ClientError};

impl Client {
    /// Claims the automatic review for this local connection, if available.
    ///
    /// # Errors
    ///
    /// The request failed or returned an unexpected answer.
    pub async fn claim_cutover_review(&self) -> Result<Option<CutoverClaim>, ClientError> {
        match self
            .request(Request::Cutover(CutoverRequest::Claim))
            .await?
        {
            Response::Cutover(CutoverResponse::Offer { claim }) => Ok(claim),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Claims an automatic review when the desktop welcome advertised an offer.
    ///
    /// # Errors
    ///
    /// The daemon could not answer the claim.
    pub async fn take_cutover_review_pending(&self) -> Result<Option<CutoverClaim>, ClientError> {
        let connection = self.connection().await?;
        if !connection.cutover_review_pending() {
            return Ok(None);
        }
        self.claim_cutover_review().await
    }

    /// Acknowledges that the desktop opened the review for its claim `token`.
    ///
    /// # Errors
    ///
    /// The daemon could not answer, or another claim superseded the token.
    pub async fn acknowledge_cutover_review(&self, token: String) -> Result<(), ClientError> {
        self.done(Request::Cutover(CutoverRequest::Acknowledge { token }))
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
}
