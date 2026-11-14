//! The folder browser's listing (ADR 0193): `Request::ListFolder` →
//! `Folder`. Part B0's stub; part B2a lists anything the daemon's user can
//! read, the same reach as a terminal on this Environment (ADR 0190).
#![expect(
    clippy::unused_async,
    reason = "part B0's stub; part B2a reads the disk"
)]

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// `Request::ListFolder`: not yet.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    path: Option<PathBuf>,
    files: bool,
) -> Result<Response, Failure> {
    let _ = (shared, path, files);
    Err(Failure::Unsupported)
}
