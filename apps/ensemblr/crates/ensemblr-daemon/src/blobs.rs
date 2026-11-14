//! Bytes in place of paths (ADR 0193): `Request::Blob` → `BlobStat` or
//! `BlobChunk`. Part B0's stub; part B2a checks reach per `BlobPlace`, by
//! calling the checks `media`, `review`, `avatars`, the Linear assets and
//! Open in already make before they hand out a path.
#![expect(
    clippy::unused_async,
    reason = "part B0's stub; part B2a reads the files"
)]

use std::sync::Arc;

use ensemblr_protocol::{BlobRequest, Failure, Response};

use crate::shared::Shared;

/// `Request::Blob`: not yet.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: BlobRequest,
) -> Result<Response, Failure> {
    let _ = (shared, request);
    Err(Failure::Unsupported)
}
