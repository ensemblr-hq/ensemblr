//! One short phrase per failure code, start cause and resume problem, which
//! the row's sentence, the tab and Workspace mark tooltips and the desktop
//! notification share (phase 23, ADR 0211), and the words of Continue at
//! reset. The sentence and the next line of a failed turn are
//! [`super::timeline`]'s; a Session that can't start has its own below.

use ensemblr_client::{ProblemKind, ResumeProblem};
use ensemblr_core::HarnessId;
use ensemblr_core::failure::{CancelledBy, Limit, StartCause};
use ensemblr_core::timeline::TurnFailure;

use ensemblr_lang::Msg;

use crate::strings::sidebar::harness;
use crate::strings::{msg, tr, tr_with};

/// The switch on a rate limit's row.
pub(crate) const CONTINUE_AT_RESET: Msg = msg("chat-problems-continue-at-reset");
/// Under a prompt the daemon sent at the reset for the user's switch.
pub(crate) const SENT_AT_RESET: Msg = msg("chat-problems-sent-at-reset");
/// Under a prompt the daemon sent at the reset for AFK.
pub(crate) const SENT_BY_AFK: Msg = msg("chat-problems-sent-by-afk");
/// A Session that never answered, in the start block's second sentence.
/// The line under a prompt that wasn't sent while the start block says why.
pub(crate) const NOT_SENT_YET: Msg = msg("chat-problems-not-sent-yet");
pub(crate) const NEVER_ANSWERED: Msg = msg("chat-problems-never-answered");
/// The disclosure under a failure, a notice and a start block.
pub(crate) const DETAILS: Msg = msg("chat-problems-details");

/// The toggle of a running sign-in's output, apart from the failure's own Details.
pub(crate) const SIGN_IN_OUTPUT: Msg = msg("chat-problems-sign-in-output");
/// Retry's label, disabled, while the start it began runs.
pub(crate) const STARTING: Msg = msg("chat-problems-starting");

/// The tail of a rate limit's countdown line while a Continue at reset is
/// armed: when `time` (a
/// clock time the caller formats) the daemon sends Continue for the user's
/// switch.
pub(crate) fn continues_at(time: &str) -> String {
    tr_with("chat-problems-continues-at", &[("time", time.into())])
}

/// The same line when AFK armed it.
pub(crate) fn afk_continues_at(time: &str) -> String {
    tr_with("chat-problems-afk-continues-at", &[("time", time.into())])
}

/// A tooltip's addition while a Continue at reset is armed.
pub(crate) fn tooltip_continues(time: &str) -> String {
    tr_with("chat-problems-tooltip-continues", &[("time", time.into())])
}

/// The HTTP status line under a failure's detail.
pub(crate) fn http_status(status: u16) -> String {
    tr_with("chat-problems-http-status", &[("status", status.into())])
}

/// What a failed turn is, in a few words: "Hit a rate limit". The row's
/// sentence starts from the same words; the tab tooltip and the
/// notification add " in {workspace}".
pub(crate) fn phrase(failure: TurnFailure) -> &'static str {
    match failure {
        TurnFailure::RateLimit { .. } => tr("chat-problems-phrase-hit-a-rate-limit"),
        TurnFailure::Billing => tr("chat-problems-phrase-stopped-on-billing"),
        TurnFailure::NotSignedIn => tr("chat-problems-phrase-lost-its-sign-in"),
        TurnFailure::Refusal => tr("chat-problems-phrase-declined"),
        TurnFailure::Interrupted => tr("chat-problems-phrase-was-stopped"),
        TurnFailure::Crash { .. } => tr("chat-problems-phrase-crashed"),
        TurnFailure::Disconnected => tr("chat-problems-phrase-lost-its-connection"),
        TurnFailure::Other => tr("chat-problems-phrase-failed"),
        TurnFailure::AccountBlocked => tr("chat-problems-phrase-account-blocked"),
        TurnFailure::ProviderUnavailable => tr("chat-problems-phrase-provider-unavailable"),
        TurnFailure::InvalidRequest => tr("chat-problems-phrase-request-rejected"),
        TurnFailure::ModelUnavailable => tr("chat-problems-phrase-model-unavailable"),
        TurnFailure::ContextFull => tr("chat-problems-phrase-ran-out-of-context"),
        TurnFailure::LimitReached { limit } => limit_phrase(limit),
        TurnFailure::Cancelled { by } => cancelled_phrase(by),
    }
}

/// What a turn that hit `limit` is, in a few words.
fn limit_phrase(limit: Limit) -> &'static str {
    match limit {
        Limit::Output => tr("chat-problems-limit-phrase-hit-its-output-limit"),
        Limit::Turns => tr("chat-problems-limit-phrase-hit-its-turn-limit"),
        Limit::Spend => tr("chat-problems-limit-phrase-hit-its-spend-limit"),
        Limit::Attempts => tr("chat-problems-limit-phrase-ran-out-of-attempts"),
    }
}

/// What a turn cancelled `by` someone is, in a few words.
fn cancelled_phrase(by: CancelledBy) -> &'static str {
    match by {
        CancelledBy::Harness => tr("chat-problems-cancelled-phrase-was-cancelled"),
        CancelledBy::Hook => tr("chat-problems-cancelled-phrase-stopped-by-a-hook"),
    }
}

/// What a mark says for a failed turn, in its tooltip and to a screen
/// reader.
pub(crate) fn mark(failure: TurnFailure) -> &'static str {
    match failure {
        TurnFailure::RateLimit { .. } => tr("chat-problems-mark-failed-rate-limited"),
        TurnFailure::Refusal => tr("chat-problems-mark-failed-the-model-refused"),
        TurnFailure::Crash { .. } => tr("chat-problems-mark-failed-the-agent-crashed"),
        TurnFailure::Disconnected => tr("chat-problems-mark-failed-lost-its-connection"),
        TurnFailure::Billing => tr("chat-problems-mark-failed-billing"),
        TurnFailure::Interrupted => tr("chat-problems-mark-stopped"),
        TurnFailure::NotSignedIn => tr("chat-problems-mark-failed-not-signed-in"),
        TurnFailure::Other => tr("chat-problems-mark-failed"),
        TurnFailure::AccountBlocked => tr("chat-problems-mark-failed-account-blocked"),
        TurnFailure::ProviderUnavailable => tr("chat-problems-mark-failed-provider-unavailable"),
        TurnFailure::InvalidRequest => tr("chat-problems-mark-failed-request-rejected"),
        TurnFailure::ModelUnavailable => tr("chat-problems-mark-failed-model-unavailable"),
        TurnFailure::ContextFull => tr("chat-problems-mark-failed-out-of-context"),
        TurnFailure::LimitReached { .. } => tr("chat-problems-mark-failed-hit-a-limit"),
        TurnFailure::Cancelled { .. } => tr("chat-problems-mark-failed-cancelled"),
    }
}

/// What a Session whose Harness didn't start or resume is, in a few words.
///
/// Takes the problem's `kind` and returns its phrase. Only the snapshot
/// scenes and tests read it: a start problem never notifies.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn problem_phrase(kind: ProblemKind) -> &'static str {
    match kind {
        ProblemKind::StartFailed { cause } => match cause {
            StartCause::NotSignedIn => tr("chat-problems-problem-phrase-lost-its-sign-in"),
            StartCause::Directory => tr("chat-problems-problem-phrase-can-t-open-its"),
            StartCause::Program => tr("chat-problems-problem-phrase-can-t-run-its"),
            StartCause::Unready { .. } | StartCause::Unknown => {
                tr("chat-problems-problem-phrase-didn-t-start")
            }
        },
        ProblemKind::ResumeFailed { reason } => match reason {
            ResumeProblem::NotFound => tr("chat-problems-problem-phrase-lost-its-conversation"),
            ResumeProblem::Refused => tr("chat-problems-problem-phrase-couldn-t-resume"),
        },
    }
}

/// What a mark says for a Session that didn't start or resume.
pub(crate) fn problem_mark(kind: ProblemKind) -> &'static str {
    match kind {
        ProblemKind::StartFailed { cause } => match cause {
            StartCause::NotSignedIn => tr("chat-problems-problem-mark-failed-not-signed-in"),
            StartCause::Directory => tr("chat-problems-problem-mark-failed-can-t-open"),
            StartCause::Program => tr("chat-problems-problem-mark-failed-can-t-run"),
            StartCause::Unready { .. } | StartCause::Unknown => {
                tr("chat-problems-problem-mark-failed-didn-t-start")
            }
        },
        ProblemKind::ResumeFailed { reason } => match reason {
            ResumeProblem::NotFound => {
                tr("chat-problems-problem-mark-failed-lost-its-conversation")
            }
            ResumeProblem::Refused => tr("chat-problems-problem-mark-failed-couldn-t-resume"),
        },
    }
}

/// The start block's first sentence: why `agent`'s Harness didn't start or
/// resume.
pub(crate) fn start_sentence(kind: ProblemKind, agent: HarnessId) -> String {
    let agent = harness(agent);
    match kind {
        ProblemKind::StartFailed { cause } => match cause {
            StartCause::NotSignedIn => tr_with(
                "chat-problems-start-not-signed-in",
                &[("agent", agent.into())],
            ),
            StartCause::Directory => {
                tr_with("chat-problems-start-directory", &[("agent", agent.into())])
            }
            StartCause::Program => {
                tr_with("chat-problems-start-program", &[("agent", agent.into())])
            }
            StartCause::Unready { exit: Some(status) } => tr_with(
                "chat-problems-start-exited",
                &[("agent", agent.into()), ("status", status.into())],
            ),
            StartCause::Unready { exit: None } | StartCause::Unknown => {
                tr_with("chat-problems-start-unknown", &[("agent", agent.into())])
            }
        },
        ProblemKind::ResumeFailed { reason } => match reason {
            ResumeProblem::NotFound => {
                tr_with("chat-problems-resume-not-found", &[("agent", agent.into())])
            }
            ResumeProblem::Refused => {
                tr_with("chat-problems-resume-refused", &[("agent", agent.into())])
            }
        },
    }
}

/// The line under the start block's sentence: what to do about it.
///
/// Takes the problem's `kind` and whether a failed message is waiting to be
/// retried (`retry`). Without one there is no Retry button, so the line
/// says that sending a message starts the Harness again.
pub(crate) fn start_next(kind: ProblemKind, retry: bool) -> &'static str {
    match (kind, retry) {
        (ProblemKind::StartFailed { cause }, _) => match (cause, retry) {
            (StartCause::NotSignedIn, _) => tr("chat-problems-start-next-sign-in-then-send"),
            (StartCause::Directory, true) => tr("chat-problems-start-next-check-the-folder-exists"),
            (StartCause::Directory, false) => {
                tr("chat-problems-start-next-check-the-folder-exists-2")
            }
            (StartCause::Program, true) => tr("chat-problems-start-next-install-or-fix-it"),
            (StartCause::Program, false) => tr("chat-problems-start-next-install-or-fix-it-2"),
            (StartCause::Unready { .. } | StartCause::Unknown, true) => {
                tr("chat-problems-start-next-retry-or-check-diagnostics")
            }
            (StartCause::Unready { .. } | StartCause::Unknown, false) => {
                tr("chat-problems-start-next-sending-a-message-starts")
            }
        },
        (ProblemKind::ResumeFailed { reason }, true) => match reason {
            ResumeProblem::NotFound => tr("chat-problems-start-next-its-saved-conversation-is"),
            ResumeProblem::Refused => tr("chat-problems-start-next-retry-or-start-a"),
        },
        (ProblemKind::ResumeFailed { reason }, false) => match reason {
            ResumeProblem::NotFound => tr("chat-problems-start-next-its-saved-conversation-is-2"),
            ResumeProblem::Refused => tr("chat-problems-start-next-sending-a-message-tries"),
        },
    }
}

/// The start block's second sentence: when the Session last answered, as
/// `ago` ("4 min ago").
pub(crate) fn last_answered(ago: &str) -> String {
    tr_with("chat-problems-last-answered", &[("ago", ago.into())])
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ProblemKind, ResumeProblem};
    use ensemblr_core::HarnessId;
    use ensemblr_core::failure::{CancelledBy, Limit, StartCause};
    use ensemblr_core::timeline::TurnFailure;

    use super::{
        afk_continues_at, continues_at, mark, phrase, problem_mark, problem_phrase, start_sentence,
    };

    /// One of each code, so a test visits every phrase.
    fn codes() -> Vec<TurnFailure> {
        vec![
            TurnFailure::RateLimit { resets_at: None },
            TurnFailure::Refusal,
            TurnFailure::Crash { exit: None },
            TurnFailure::Disconnected,
            TurnFailure::Billing,
            TurnFailure::Interrupted,
            TurnFailure::NotSignedIn,
            TurnFailure::Other,
            TurnFailure::AccountBlocked,
            TurnFailure::ProviderUnavailable,
            TurnFailure::InvalidRequest,
            TurnFailure::ModelUnavailable,
            TurnFailure::ContextFull,
            TurnFailure::LimitReached {
                limit: Limit::Output,
            },
            TurnFailure::LimitReached {
                limit: Limit::Turns,
            },
            TurnFailure::LimitReached {
                limit: Limit::Spend,
            },
            TurnFailure::LimitReached {
                limit: Limit::Attempts,
            },
            TurnFailure::Cancelled {
                by: CancelledBy::Harness,
            },
            TurnFailure::Cancelled {
                by: CancelledBy::Hook,
            },
        ]
    }

    #[test]
    fn every_code_has_its_own_phrase_and_its_mark_says_failed() {
        let phrases: Vec<&str> = codes().into_iter().map(phrase).collect();
        let mut unique = phrases.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), phrases.len());
        for failure in codes() {
            let said = mark(failure);
            assert!(said.starts_with("Failed") || said == "Stopped", "{said}");
        }
        assert_eq!(phrase(TurnFailure::NotSignedIn), "Lost its sign-in");
    }

    #[test]
    fn a_start_or_resume_problem_has_a_phrase_a_mark_and_a_sentence() {
        let kinds = [
            ProblemKind::StartFailed {
                cause: StartCause::NotSignedIn,
            },
            ProblemKind::StartFailed {
                cause: StartCause::Directory,
            },
            ProblemKind::StartFailed {
                cause: StartCause::Program,
            },
            ProblemKind::StartFailed {
                cause: StartCause::Unready { exit: Some(2) },
            },
            ProblemKind::StartFailed {
                cause: StartCause::Unready { exit: None },
            },
            ProblemKind::StartFailed {
                cause: StartCause::Unknown,
            },
            ProblemKind::ResumeFailed {
                reason: ResumeProblem::NotFound,
            },
            ProblemKind::ResumeFailed {
                reason: ResumeProblem::Refused,
            },
        ];
        for kind in kinds {
            assert_ne!(problem_phrase(kind), "");
            assert!(problem_mark(kind).starts_with("Failed"));
            assert!(start_sentence(kind, HarnessId::Codex).starts_with("Codex"));
        }
        assert_eq!(
            start_sentence(
                ProblemKind::StartFailed {
                    cause: StartCause::Unready { exit: Some(2) }
                },
                HarnessId::Pi
            ),
            "Pi exited with status 2 while starting."
        );
    }

    #[test]
    fn an_armed_continue_says_when_and_who() {
        assert_eq!(continues_at("14:05"), "continues at 14:05");
        assert_eq!(afk_continues_at("14:05"), "AFK continues at 14:05");
    }
}
