//! What a failed turn offers to do about it (phase 8, Builder B): only
//! the recoveries each `TurnFailure` earns (the phase 8 plan, §1.4). A
//! rate limit offers Continue, with a countdown to its reset; billing,
//! Continue; a refusal, Edit prompt; a crash, a lost connection or
//! anything else, Retry; signed out, the command to sign in, as text, and
//! Retry once that is done; an interrupted turn, nothing. A tool refused in
//! Read only offers to change the Workspace's Permission mode.

use ensemblr_core::permission::PermissionMode;
use ensemblr_core::timeline::TurnFailure;

/// One thing a failure row offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Recovery {
    /// Sends the Session a message to carry on: a rate limit or billing
    /// stop, once cleared. The composer sends it (`command::chat::Recover`).
    Continue,
    /// Sends the turn's prompt again through the composer, so the follow-up
    /// rules apply (`command::chat::Recover`).
    Retry,
    /// Puts the turn's prompt back in the draft, sending nothing
    /// (`command::chat::Recover`).
    EditPrompt,
    /// Opens the Workspace's Permission mode menu, on the row itself.
    ChangePermissionMode,
}

impl Recovery {
    /// The id its button hands back.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::Retry => "retry",
            Self::EditPrompt => "edit-prompt",
            Self::ChangePermissionMode => "permission-mode",
        }
    }

    /// The recovery whose button handed back `id`.
    pub(crate) fn of_id(id: &str) -> Option<Self> {
        [
            Self::Continue,
            Self::Retry,
            Self::EditPrompt,
            Self::ChangePermissionMode,
        ]
        .into_iter()
        .find(|recovery| recovery.id() == id)
    }
}

/// The id the Permission mode menu hands back for `mode`.
pub(crate) const fn mode_id(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::WorkspaceTrusted => "mode-workspace-trusted",
        PermissionMode::ApprovalRequired => "mode-approval-required",
        PermissionMode::ReadOnly => "mode-read-only",
    }
}

/// The mode whose menu item handed back `id`.
pub(crate) fn mode_of_id(id: &str) -> Option<PermissionMode> {
    PermissionMode::ALL
        .into_iter()
        .find(|mode| mode_id(*mode) == id)
}

/// What a row for `failure` offers, in the order its buttons show.
pub(crate) const fn recoveries(failure: TurnFailure) -> &'static [Recovery] {
    match failure {
        TurnFailure::RateLimit { .. } | TurnFailure::Billing => &[Recovery::Continue],
        TurnFailure::Refusal => &[Recovery::EditPrompt],
        TurnFailure::Crash { .. }
        | TurnFailure::Disconnected
        | TurnFailure::NotSignedIn
        | TurnFailure::Other
        | TurnFailure::AccountBlocked
        | TurnFailure::ProviderUnavailable
        | TurnFailure::InvalidRequest
        | TurnFailure::ModelUnavailable
        | TurnFailure::ContextFull
        | TurnFailure::LimitReached { .. }
        | TurnFailure::Cancelled { .. } => &[Recovery::Retry],
        TurnFailure::Interrupted => &[],
    }
}

/// What the row of a tool refused because the Workspace is Read only
/// offers.
pub(crate) const REFUSED: &[Recovery] = &[Recovery::ChangePermissionMode];

#[cfg(test)]
mod tests {
    use ensemblr_core::timeline::TurnFailure;

    use super::{REFUSED, Recovery, recoveries};

    #[test]
    fn failure_recoveries_per_code() {
        let cases = [
            (
                TurnFailure::RateLimit {
                    resets_at: Some(1_792_000_100_000),
                },
                &[Recovery::Continue][..],
            ),
            (
                TurnFailure::RateLimit { resets_at: None },
                &[Recovery::Continue],
            ),
            (TurnFailure::Billing, &[Recovery::Continue]),
            (TurnFailure::Refusal, &[Recovery::EditPrompt]),
            (TurnFailure::Crash { exit: Some(101) }, &[Recovery::Retry]),
            (TurnFailure::Crash { exit: None }, &[Recovery::Retry]),
            (TurnFailure::Disconnected, &[Recovery::Retry]),
            (TurnFailure::NotSignedIn, &[Recovery::Retry]),
            (TurnFailure::Other, &[Recovery::Retry]),
            (TurnFailure::Interrupted, &[]),
        ];
        for (failure, offered) in cases {
            assert_eq!(recoveries(failure), offered, "{failure:?}");
        }
        assert_eq!(REFUSED, [Recovery::ChangePermissionMode]);
    }

    #[test]
    fn a_recovery_and_a_mode_come_back_from_their_ids() {
        for recovery in [Recovery::Continue, Recovery::Retry, Recovery::EditPrompt] {
            assert_eq!(Recovery::of_id(recovery.id()), Some(recovery));
        }
        for mode in ensemblr_core::permission::PermissionMode::ALL {
            assert_eq!(super::mode_of_id(super::mode_id(mode)), Some(mode));
        }
        assert_eq!(Recovery::of_id("nothing"), None);
    }

    #[test]
    fn only_a_rate_limit_or_billing_offers_to_continue() {
        let continues = [
            TurnFailure::RateLimit { resets_at: None },
            TurnFailure::Refusal,
            TurnFailure::Crash { exit: None },
            TurnFailure::Disconnected,
            TurnFailure::Billing,
            TurnFailure::Interrupted,
            TurnFailure::NotSignedIn,
            TurnFailure::Other,
        ]
        .into_iter()
        .filter(|failure| recoveries(*failure).contains(&Recovery::Continue))
        .count();
        assert_eq!(continues, 2);
    }
}
