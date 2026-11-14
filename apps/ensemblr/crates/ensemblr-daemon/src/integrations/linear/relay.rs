//! Linear's sign-in relayed through the app (ADR 0193): a `relay` on
//! `LinearSignIn`, `FinishLinearSignIn`, and on the app's own Environment
//! `BindLinearCallback`, `AwaitLinearCallback` and `CancelLinearCallback`.
//! Part B0's stub; part B2b fills it in.
#![expect(
    clippy::unused_async,
    reason = "part B0's stub; part B2b binds the callback and finishes the sign-in"
)]

use std::sync::Arc;

use ensemblr_protocol::{Failure, IntegrationsRequest, Response};

use crate::shared::Shared;

/// The answer to a relayed sign-in's requests: not yet.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    let _ = (shared, request);
    Err(Failure::Unsupported)
}
