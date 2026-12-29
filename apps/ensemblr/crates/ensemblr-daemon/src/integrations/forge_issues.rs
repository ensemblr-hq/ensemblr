//! GitHub and GitLab issues in the Issues view (ADR 0314). A forge is no
//! Tracker account (ADR 0253), so these requests stay beside the seam.

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the reads, the writes and Workspace creation of ADR 0314 ask it"
    )
)]
pub(crate) mod index;

use ensemblr_protocol::{Failure, Response};

/// Answers one of the forge issue requests.
///
/// # Errors
///
/// [`Failure::Unsupported`]: the daemon neither reads nor writes them yet.
pub(crate) const fn handle() -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}
