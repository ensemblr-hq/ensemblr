//! Uploads (ADR 0193): `Request::Upload` → `UploadStarted` or `Done`. Part
//! B0's stub; part B2a keeps each upload under `<data>/uploads/` and sweeps
//! the unfinished after an hour, and `attachments` turns a finished one into
//! `AttachmentSource::Uploaded`.
#![expect(
    clippy::unused_async,
    reason = "part B0's stub; part B2a writes the files"
)]

use std::sync::Arc;

use ensemblr_protocol::{Failure, Response, UploadRequest};

use crate::shared::Shared;

/// `Request::Upload`: not yet.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: UploadRequest,
) -> Result<Response, Failure> {
    let _ = (shared, request);
    Err(Failure::Unsupported)
}
