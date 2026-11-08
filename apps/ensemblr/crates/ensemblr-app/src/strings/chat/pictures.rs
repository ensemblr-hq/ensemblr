//! What a picture's placeholder in an answer says when the daemon didn't
//! show it (ADR 0132).

use ensemblr_client::{BlockReason, MediaProblem};

/// When the daemon couldn't be asked.
pub(crate) const UNASKED: &str = "Couldn't ask for it. It shows once the daemon is back.";

/// Why the daemon didn't show a picture, in plain words.
pub(crate) const fn why(reason: BlockReason) -> &'static str {
    match reason {
        BlockReason::OutsideWorktree => "It's outside this Workspace's worktree.",
        BlockReason::WebOff => "Pictures from the web are off in Settings.",
        BlockReason::NotHttps => "Its address isn't secure, so it wasn't loaded.",
        BlockReason::Failed(MediaProblem::Missing) => "There's no such file.",
        BlockReason::Failed(MediaProblem::TooLarge) => "It's larger than 10 MB.",
        BlockReason::Failed(MediaProblem::NotAnImage) => "It isn't a picture.",
        BlockReason::Failed(MediaProblem::LocalAddress) => {
            "It's on this computer's network, which answers can't reach."
        }
        BlockReason::Failed(MediaProblem::Unreachable) => "Couldn't reach it.",
    }
}
