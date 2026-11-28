//! One short phrase per failure code, start cause and resume problem, which
//! the row's sentence, the tab and Workspace mark tooltips and the desktop
//! notification share (phase 23, ADR 0211), and the words of Continue at
//! reset. The sentence and the next line of a failed turn are
//! [`super::timeline`]'s; a Session that can't start has its own below.

use ensemblr_client::{ProblemKind, ResumeProblem};
use ensemblr_core::HarnessId;
use ensemblr_core::failure::{CancelledBy, Limit, StartCause};
use ensemblr_core::timeline::TurnFailure;

use crate::strings::sidebar::harness;

/// The switch on a rate limit's row.
pub(crate) const CONTINUE_AT_RESET: &str = "Continue at reset";
/// Under a prompt the daemon sent at the reset for the user's switch.
pub(crate) const SENT_AT_RESET: &str = "Sent at the reset";
/// Under a prompt the daemon sent at the reset for AFK.
pub(crate) const SENT_BY_AFK: &str = "Sent by AFK at the reset";
/// A Session that never answered, in the start block's second sentence.
/// The line under a prompt that wasn't sent while the start block says why.
pub(crate) const NOT_SENT_YET: &str = "Not sent yet";
pub(crate) const NEVER_ANSWERED: &str = "It hasn't answered yet.";
/// The disclosure under a failure, a notice and a start block.
pub(crate) const DETAILS: &str = "Details";

/// The toggle of a running sign-in's output, apart from the failure's own Details.
pub(crate) const SIGN_IN_OUTPUT: &str = "Sign-in output";
/// Retry's label, disabled, while the start it began runs.
pub(crate) const STARTING: &str = "Starting…";

/// The tail of a rate limit's countdown line while a Continue at reset is
/// armed: when `time` (a
/// clock time the caller formats) the daemon sends Continue for the user's
/// switch.
pub(crate) fn continues_at(time: &str) -> String {
    format!("continues at {time}")
}

/// The same line when AFK armed it.
pub(crate) fn afk_continues_at(time: &str) -> String {
    format!("AFK continues at {time}")
}

/// A tooltip's addition while a Continue at reset is armed.
pub(crate) fn tooltip_continues(time: &str) -> String {
    format!("continues at {time}")
}

/// The HTTP status line under a failure's detail.
pub(crate) fn http_status(status: u16) -> String {
    format!("HTTP {status}")
}

/// What a failed turn is, in a few words: "Hit a rate limit". The row's
/// sentence starts from the same words; the tab tooltip and the
/// notification add " in {workspace}".
pub(crate) const fn phrase(failure: TurnFailure) -> &'static str {
    match failure {
        TurnFailure::RateLimit { .. } => "Hit a rate limit",
        TurnFailure::Billing => "Stopped on billing",
        TurnFailure::NotSignedIn => "Lost its sign-in",
        TurnFailure::Refusal => "Declined",
        TurnFailure::Interrupted => "Was stopped",
        TurnFailure::Crash { .. } => "Crashed",
        TurnFailure::Disconnected => "Lost its connection",
        TurnFailure::Other => "Failed",
        TurnFailure::AccountBlocked => "Account blocked",
        TurnFailure::ProviderUnavailable => "Provider unavailable",
        TurnFailure::InvalidRequest => "Request rejected",
        TurnFailure::ModelUnavailable => "Model unavailable",
        TurnFailure::ContextFull => "Ran out of context",
        TurnFailure::LimitReached { limit } => limit_phrase(limit),
        TurnFailure::Cancelled { by } => cancelled_phrase(by),
    }
}

/// What a turn that hit `limit` is, in a few words.
const fn limit_phrase(limit: Limit) -> &'static str {
    match limit {
        Limit::Output => "Hit its output limit",
        Limit::Turns => "Hit its turn limit",
        Limit::Spend => "Hit its spend limit",
        Limit::Attempts => "Ran out of attempts",
    }
}

/// What a turn cancelled `by` someone is, in a few words.
const fn cancelled_phrase(by: CancelledBy) -> &'static str {
    match by {
        CancelledBy::Harness => "Was cancelled",
        CancelledBy::Hook => "Stopped by a hook",
    }
}

/// What a mark says for a failed turn, in its tooltip and to a screen
/// reader.
pub(crate) const fn mark(failure: TurnFailure) -> &'static str {
    match failure {
        TurnFailure::RateLimit { .. } => "Failed: rate limited",
        TurnFailure::Refusal => "Failed: the model refused",
        TurnFailure::Crash { .. } => "Failed: the agent crashed",
        TurnFailure::Disconnected => "Failed: lost its connection",
        TurnFailure::Billing => "Failed: billing",
        TurnFailure::Interrupted => "Stopped",
        TurnFailure::NotSignedIn => "Failed: not signed in",
        TurnFailure::Other => "Failed",
        TurnFailure::AccountBlocked => "Failed: account blocked",
        TurnFailure::ProviderUnavailable => "Failed: provider unavailable",
        TurnFailure::InvalidRequest => "Failed: request rejected",
        TurnFailure::ModelUnavailable => "Failed: model unavailable",
        TurnFailure::ContextFull => "Failed: out of context",
        TurnFailure::LimitReached { .. } => "Failed: hit a limit",
        TurnFailure::Cancelled { .. } => "Failed: cancelled",
    }
}

/// What a Session whose Harness didn't start or resume is, in a few words.
///
/// Takes the problem's `kind` and returns its phrase. Only the snapshot
/// scenes and tests read it: a start problem never notifies.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) const fn problem_phrase(kind: ProblemKind) -> &'static str {
    match kind {
        ProblemKind::StartFailed { cause } => match cause {
            StartCause::NotSignedIn => "Lost its sign-in",
            StartCause::Directory => "Can't open its folder",
            StartCause::Program => "Can't run its agent",
            StartCause::Unready { .. } | StartCause::Unknown => "Didn't start",
        },
        ProblemKind::ResumeFailed { reason } => match reason {
            ResumeProblem::NotFound => "Lost its conversation",
            ResumeProblem::Refused => "Couldn't resume",
        },
    }
}

/// What a mark says for a Session that didn't start or resume.
pub(crate) const fn problem_mark(kind: ProblemKind) -> &'static str {
    match kind {
        ProblemKind::StartFailed { cause } => match cause {
            StartCause::NotSignedIn => "Failed: not signed in",
            StartCause::Directory => "Failed: can't open its folder",
            StartCause::Program => "Failed: can't run its agent",
            StartCause::Unready { .. } | StartCause::Unknown => "Failed: didn't start",
        },
        ProblemKind::ResumeFailed { reason } => match reason {
            ResumeProblem::NotFound => "Failed: lost its conversation",
            ResumeProblem::Refused => "Failed: couldn't resume",
        },
    }
}

/// The start block's first sentence: why `agent`'s Harness didn't start or
/// resume.
pub(crate) fn start_sentence(kind: ProblemKind, agent: HarnessId) -> String {
    let agent = harness(agent);
    match kind {
        ProblemKind::StartFailed { cause } => match cause {
            StartCause::NotSignedIn => format!("{agent} isn't signed in."),
            StartCause::Directory => format!("{agent} can't use this chat's folder."),
            StartCause::Program => format!("{agent} can't run on this computer."),
            StartCause::Unready { exit: Some(status) } => {
                format!("{agent} exited with status {status} while starting.")
            }
            StartCause::Unready { exit: None } | StartCause::Unknown => {
                format!("{agent} didn't start.")
            }
        },
        ProblemKind::ResumeFailed { reason } => match reason {
            ResumeProblem::NotFound => format!("{agent} no longer has this conversation."),
            ResumeProblem::Refused => format!("{agent} wouldn't resume this conversation."),
        },
    }
}

/// The line under the start block's sentence: what to do about it.
///
/// Takes the problem's `kind` and whether a failed message is waiting to be
/// retried (`retry`). Without one there is no Retry button, so the line
/// says that sending a message starts the Harness again.
pub(crate) const fn start_next(kind: ProblemKind, retry: bool) -> &'static str {
    match (kind, retry) {
        (ProblemKind::StartFailed { cause }, _) => match (cause, retry) {
            (StartCause::NotSignedIn, _) => "Sign in, then send again.",
            (StartCause::Directory, true) => {
                "Check the folder exists and Ensemblr can read it, then retry."
            }
            (StartCause::Directory, false) => {
                "Check the folder exists and Ensemblr can read it, then send a message."
            }
            (StartCause::Program, true) => "Install or fix it in Setup, then retry.",
            (StartCause::Program, false) => "Install or fix it in Setup, then send a message.",
            (StartCause::Unready { .. } | StartCause::Unknown, true) => {
                "Retry, or check Diagnostics for what it said."
            }
            (StartCause::Unready { .. } | StartCause::Unknown, false) => {
                "Sending a message starts it again. Diagnostics has what it said."
            }
        },
        (ProblemKind::ResumeFailed { reason }, true) => match reason {
            ResumeProblem::NotFound => {
                "Its saved conversation is gone. This transcript stays readable here; a new Session is a separate conversation, with your message in its draft."
            }
            ResumeProblem::Refused => "Retry, or start a new Session with your message.",
        },
        (ProblemKind::ResumeFailed { reason }, false) => match reason {
            ResumeProblem::NotFound => {
                "Its saved conversation is gone. This transcript stays readable here; a new Session is a separate conversation."
            }
            ResumeProblem::Refused => "Sending a message tries again, or start a new Session.",
        },
    }
}

/// The start block's second sentence: when the Session last answered, as
/// `ago` ("4 min ago").
pub(crate) fn last_answered(ago: &str) -> String {
    format!("It last answered {ago}.")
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
