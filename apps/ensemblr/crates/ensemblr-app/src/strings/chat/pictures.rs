//! What a picture's placeholder in an answer says when the daemon didn't
//! show it (ADR 0132).

use ensemblr_client::{BlockReason, MediaProblem};
use ensemblr_lang::Msg;

use crate::strings::{msg, tr};

/// When the daemon couldn't be asked.
pub(crate) const UNASKED: Msg = msg("chat-pictures-unasked");

/// Why the daemon didn't show a picture, in plain words.
pub(crate) fn why(reason: BlockReason) -> &'static str {
    match reason {
        BlockReason::OutsideWorktree => tr("chat-pictures-outside-worktree"),
        BlockReason::WebOff => tr("chat-pictures-web-off"),
        BlockReason::NotHttps => tr("chat-pictures-not-https"),
        BlockReason::Failed(MediaProblem::Missing) => tr("chat-pictures-missing"),
        BlockReason::Failed(MediaProblem::TooLarge) => tr("chat-pictures-too-large"),
        BlockReason::Failed(MediaProblem::NotAnImage) => tr("chat-pictures-not-an-image"),
        BlockReason::Failed(MediaProblem::LocalAddress) => tr("chat-pictures-local-address"),
        BlockReason::Failed(MediaProblem::Unreachable) => tr("chat-pictures-unreachable"),
    }
}
