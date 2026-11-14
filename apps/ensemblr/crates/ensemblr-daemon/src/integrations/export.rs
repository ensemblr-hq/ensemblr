//! Copying a sign-in to another Environment (ADR 0191, 0193):
//! `ExportSignIn` → `SignInExported` and `ImportGhToken` → `Done`. Part B0's
//! stub; part B2b reads the Infisical account's client secret from the
//! keyring and `gh`'s token with `gh auth token`, and gives `gh` one with
//! `gh auth login --with-token`.
#![expect(
    clippy::unused_async,
    reason = "part B0's stub; part B2b reads and writes the sign-ins"
)]

use std::sync::Arc;

use ensemblr_protocol::{Failure, IntegrationsRequest, Response};

use crate::shared::Shared;

/// The answer to `ExportSignIn` and `ImportGhToken`: not yet.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    let _ = (shared, request);
    Err(Failure::Unsupported)
}
