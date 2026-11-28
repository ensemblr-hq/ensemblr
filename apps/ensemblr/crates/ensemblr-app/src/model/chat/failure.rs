//! What a failed turn, a Session that can't start and a refused tool offer
//! to do about it (phase 8, Builder B; phase 23, U1): only the recoveries
//! each code earns, by the table in the phase 23 plan. A rate limit or a
//! billing stop offers Continue; a refusal, Edit prompt; a signed-out
//! Harness, Sign in in place; a withdrawn model, Switch model; a full
//! context window, a New Session; a crash, Open diagnostics beside Retry;
//! an interrupted turn, nothing. A tool refused for Plan Mode, AFK or an
//! Off Connector offers the action that undoes it.

use ensemblr_client::{ProblemKind, ResumeProblem};
use ensemblr_core::HarnessId;
use ensemblr_core::failure::StartCause;
use ensemblr_core::permission::{PermissionMode, RefuseReason};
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
    /// Runs the Harness's own sign-in in place, through Setup's fix controls.
    SignIn,
    /// Opens the composer's model picker.
    SwitchModel,
    /// Opens a Session on the same Harness and model with the failed prompt
    /// in its draft.
    NewSession,
    /// Opens the provider's status page ([`status_page`]).
    StatusPage,
    /// Opens Settings, Diagnostics.
    OpenDiagnostics,
    /// Opens Settings, Setup.
    OpenSetup,
    /// Opens Settings, Connectors.
    OpenConnectors,
    /// Ends the Harness's process; the next message resumes the Session.
    Restart,
    /// Copies the working directory that couldn't be used.
    CopyPath,
    /// Turns Plan Mode off for the Session.
    TurnOffPlanMode,
    /// Turns AFK off for the Session.
    TurnOffAfk,
}

/// Every recovery, in the order [`Recovery::of_id`] searches.
const ALL: [Recovery; 15] = [
    Recovery::Continue,
    Recovery::Retry,
    Recovery::EditPrompt,
    Recovery::ChangePermissionMode,
    Recovery::SignIn,
    Recovery::SwitchModel,
    Recovery::NewSession,
    Recovery::StatusPage,
    Recovery::OpenDiagnostics,
    Recovery::OpenSetup,
    Recovery::OpenConnectors,
    Recovery::Restart,
    Recovery::CopyPath,
    Recovery::TurnOffPlanMode,
    Recovery::TurnOffAfk,
];

impl Recovery {
    /// The id its button hands back.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::Retry => "retry",
            Self::EditPrompt => "edit-prompt",
            Self::ChangePermissionMode => "permission-mode",
            Self::SignIn => "sign-in",
            Self::SwitchModel => "switch-model",
            Self::NewSession => "new-session",
            Self::StatusPage => "status-page",
            Self::OpenDiagnostics => "open-diagnostics",
            Self::OpenSetup => "open-setup",
            Self::OpenConnectors => "open-connectors",
            Self::Restart => "restart",
            Self::CopyPath => "copy-path",
            Self::TurnOffPlanMode => "turn-off-plan-mode",
            Self::TurnOffAfk => "turn-off-afk",
        }
    }

    /// The recovery whose button handed back `id`.
    pub(crate) fn of_id(id: &str) -> Option<Self> {
        ALL.into_iter().find(|recovery| recovery.id() == id)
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

/// What a row for `failure` offers, in the order its buttons show, for
/// any Harness: Open status page is in the list even where
/// [`recoveries_on`] drops it.
pub(crate) const fn recoveries(failure: TurnFailure) -> &'static [Recovery] {
    match failure {
        TurnFailure::NotSignedIn => &[Recovery::SignIn, Recovery::Retry],
        TurnFailure::RateLimit { .. } | TurnFailure::Billing => &[Recovery::Continue],
        TurnFailure::Refusal => &[Recovery::EditPrompt],
        TurnFailure::AccountBlocked | TurnFailure::Disconnected | TurnFailure::Other => {
            &[Recovery::Retry]
        }
        TurnFailure::ProviderUnavailable => &[Recovery::Retry, Recovery::StatusPage],
        TurnFailure::InvalidRequest => &[Recovery::EditPrompt, Recovery::Retry],
        TurnFailure::ModelUnavailable => &[Recovery::SwitchModel, Recovery::Retry],
        TurnFailure::ContextFull => &[Recovery::EditPrompt, Recovery::NewSession],
        TurnFailure::LimitReached { .. } => &[Recovery::Continue, Recovery::EditPrompt],
        TurnFailure::Cancelled { .. } => &[Recovery::Continue, Recovery::Retry],
        TurnFailure::Crash { .. } => &[Recovery::Retry, Recovery::OpenDiagnostics],
        TurnFailure::Interrupted => &[],
    }
}

/// What a row for `failure` offers on `agent`: [`recoveries`] without Open
/// status page when the Harness has no status page ([`status_page`]).
pub(crate) fn recoveries_on(failure: TurnFailure, agent: Option<HarnessId>) -> Vec<Recovery> {
    let has_page = agent.is_some_and(|agent| status_page(agent).is_some());
    recoveries(failure)
        .iter()
        .copied()
        .filter(|recovery| *recovery != Recovery::StatusPage || has_page)
        .collect()
}

/// Claude Code's status page.
pub(crate) const CLAUDE_STATUS_PAGE: &str = "https://status.claude.com";

/// Codex's status page, which is `OpenAI`'s.
pub(crate) const CODEX_STATUS_PAGE: &str = "https://status.openai.com";

/// The page that says whether `harness`'s provider is down: none for Pi,
/// which runs on any provider, and none for the fake Harness.
pub(crate) const fn status_page(harness: HarnessId) -> Option<&'static str> {
    match harness {
        HarnessId::ClaudeCode => Some(CLAUDE_STATUS_PAGE),
        HarnessId::Codex => Some(CODEX_STATUS_PAGE),
        HarnessId::Pi | HarnessId::Fake => None,
    }
}

/// What the block of a Session whose Harness didn't start or resume
/// offers, in the order its buttons show.
pub(crate) const fn start_recoveries(kind: ProblemKind) -> &'static [Recovery] {
    match kind {
        ProblemKind::StartFailed { cause } => match cause {
            StartCause::NotSignedIn => &[Recovery::SignIn, Recovery::Retry],
            StartCause::Directory => &[Recovery::Retry, Recovery::OpenDiagnostics],
            StartCause::Program => &[Recovery::OpenSetup, Recovery::Retry],
            StartCause::Unready { .. } | StartCause::Unknown => &[
                Recovery::Retry,
                Recovery::OpenDiagnostics,
                Recovery::OpenSetup,
            ],
        },
        ProblemKind::ResumeFailed { reason } => match reason {
            ResumeProblem::NotFound => &[Recovery::NewSession, Recovery::Retry],
            ResumeProblem::Refused => &[
                Recovery::Retry,
                Recovery::NewSession,
                Recovery::OpenDiagnostics,
            ],
        },
    }
}

/// What the row of a tool refused for `reason` offers: the action that
/// undoes the refusal, when there is one.
pub(crate) const fn refused_recoveries(reason: RefuseReason) -> &'static [Recovery] {
    match reason {
        RefuseReason::ReadOnly => &[Recovery::ChangePermissionMode],
        RefuseReason::PlanMode => &[Recovery::TurnOffPlanMode],
        RefuseReason::Afk | RefuseReason::AfkHistory => &[Recovery::TurnOffAfk],
        RefuseReason::ConnectorOff => &[Recovery::OpenConnectors],
        RefuseReason::Unvouched
        | RefuseReason::ComputeQueue
        | RefuseReason::LinkedDirectory
        | RefuseReason::OtherWorktree
        | RefuseReason::NotPlanning
        | RefuseReason::PlanEnter
        | RefuseReason::Descendant
        | RefuseReason::Unreachable
        | RefuseReason::Unanswered => &[],
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ProblemKind, ResumeProblem};
    use ensemblr_core::HarnessId;
    use ensemblr_core::failure::{CancelledBy, Limit, StartCause};
    use ensemblr_core::permission::RefuseReason;
    use ensemblr_core::timeline::TurnFailure;

    use super::{
        Recovery, recoveries, recoveries_on, refused_recoveries, start_recoveries, status_page,
    };

    #[test]
    fn failure_recoveries_per_code() {
        use Recovery::{
            Continue, EditPrompt, NewSession, OpenDiagnostics, Retry, SignIn, StatusPage,
            SwitchModel,
        };
        let cases: [(TurnFailure, &[Recovery]); 16] = [
            (
                TurnFailure::RateLimit {
                    resets_at: Some(1_792_000_100_000),
                },
                &[Continue],
            ),
            (TurnFailure::RateLimit { resets_at: None }, &[Continue]),
            (TurnFailure::Billing, &[Continue]),
            (TurnFailure::Refusal, &[EditPrompt]),
            (
                TurnFailure::Crash { exit: Some(101) },
                &[Retry, OpenDiagnostics],
            ),
            (TurnFailure::Crash { exit: None }, &[Retry, OpenDiagnostics]),
            (TurnFailure::Disconnected, &[Retry]),
            (TurnFailure::NotSignedIn, &[SignIn, Retry]),
            (TurnFailure::Other, &[Retry]),
            (TurnFailure::Interrupted, &[]),
            (TurnFailure::AccountBlocked, &[Retry]),
            (TurnFailure::ProviderUnavailable, &[Retry, StatusPage]),
            (TurnFailure::InvalidRequest, &[EditPrompt, Retry]),
            (TurnFailure::ModelUnavailable, &[SwitchModel, Retry]),
            (TurnFailure::ContextFull, &[EditPrompt, NewSession]),
            (
                TurnFailure::LimitReached {
                    limit: Limit::Turns,
                },
                &[Continue, EditPrompt],
            ),
        ];
        for (failure, offered) in cases {
            assert_eq!(recoveries(failure), offered, "{failure:?}");
        }
        for by in [CancelledBy::Harness, CancelledBy::Hook] {
            assert_eq!(recoveries(TurnFailure::Cancelled { by }), [Continue, Retry]);
        }
    }

    #[test]
    fn open_status_page_needs_a_harness_with_one() {
        let failure = TurnFailure::ProviderUnavailable;
        for (agent, offers) in [
            (Some(HarnessId::ClaudeCode), true),
            (Some(HarnessId::Codex), true),
            (Some(HarnessId::Pi), false),
            (None, false),
        ] {
            assert_eq!(
                recoveries_on(failure, agent).contains(&Recovery::StatusPage),
                offers,
                "{agent:?}"
            );
        }
        assert_eq!(status_page(HarnessId::Pi), None);
        assert!(status_page(HarnessId::Codex).is_some_and(|url| url.starts_with("https://")));
        assert_eq!(
            recoveries_on(TurnFailure::Billing, None),
            [Recovery::Continue]
        );
    }

    #[test]
    fn start_and_resume_problems_offer_by_cause() {
        use Recovery::{NewSession, OpenDiagnostics, OpenSetup, Retry, SignIn};
        let start = |cause| start_recoveries(ProblemKind::StartFailed { cause });
        assert_eq!(start(StartCause::NotSignedIn), [SignIn, Retry]);
        assert_eq!(start(StartCause::Directory), [Retry, OpenDiagnostics]);
        assert_eq!(start(StartCause::Program), [OpenSetup, Retry]);
        assert_eq!(
            start(StartCause::Unready { exit: Some(1) }),
            [Retry, OpenDiagnostics, OpenSetup]
        );
        assert_eq!(
            start(StartCause::Unknown),
            [Retry, OpenDiagnostics, OpenSetup]
        );
        let resume = |reason| start_recoveries(ProblemKind::ResumeFailed { reason });
        assert_eq!(resume(ResumeProblem::NotFound), [NewSession, Retry]);
        assert_eq!(
            resume(ResumeProblem::Refused),
            [Retry, NewSession, OpenDiagnostics]
        );
    }

    #[test]
    fn a_refused_tool_offers_the_action_that_undoes_it() {
        let offered = |reason| refused_recoveries(reason);
        assert_eq!(
            offered(RefuseReason::ReadOnly),
            [Recovery::ChangePermissionMode]
        );
        assert_eq!(offered(RefuseReason::PlanMode), [Recovery::TurnOffPlanMode]);
        assert_eq!(offered(RefuseReason::Afk), [Recovery::TurnOffAfk]);
        assert_eq!(offered(RefuseReason::AfkHistory), [Recovery::TurnOffAfk]);
        assert_eq!(
            offered(RefuseReason::ConnectorOff),
            [Recovery::OpenConnectors]
        );
        assert_eq!(offered(RefuseReason::ComputeQueue), &[][..]);
    }

    #[test]
    fn a_recovery_and_a_mode_come_back_from_their_ids() {
        for recovery in super::ALL {
            assert_eq!(Recovery::of_id(recovery.id()), Some(recovery));
        }
        for mode in ensemblr_core::permission::PermissionMode::ALL {
            assert_eq!(super::mode_of_id(super::mode_id(mode)), Some(mode));
        }
        assert_eq!(Recovery::of_id("nothing"), None);
    }

    #[test]
    fn only_a_rate_limit_billing_limit_or_cancel_offers_to_continue() {
        let continues = [
            TurnFailure::RateLimit { resets_at: None },
            TurnFailure::Refusal,
            TurnFailure::Crash { exit: None },
            TurnFailure::Disconnected,
            TurnFailure::Billing,
            TurnFailure::Interrupted,
            TurnFailure::NotSignedIn,
            TurnFailure::Other,
            TurnFailure::LimitReached {
                limit: Limit::Output,
            },
            TurnFailure::Cancelled {
                by: CancelledBy::Hook,
            },
        ]
        .into_iter()
        .filter(|failure| recoveries(*failure).contains(&Recovery::Continue))
        .count();
        assert_eq!(continues, 4);
    }
}
