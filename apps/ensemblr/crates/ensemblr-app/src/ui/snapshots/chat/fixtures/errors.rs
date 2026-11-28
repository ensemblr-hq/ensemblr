//! The Harness error fixtures (phase 23, U1): a failed turn of every code
//! with its detail, every notice, every start cause and resume problem,
//! every live status and an armed Continue at reset, as the scenes of U2,
//! U3 and U4 and the view-model tests take them. Fixed text and times, the
//! frozen clock's.

use ensemblr_client::{ContinueAt, LiveStatus, ProblemKind, ResumeProblem, SessionProblem};
use ensemblr_core::failure::{
    CancelledBy, ConnectorTrouble, ContinueBy, DetailSource, FailureDetail, Limit, StartCause,
    WarningSource,
};
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineEntry, TurnFailure};

use super::{NOW, entry};

/// A detail of `source` saying `text`, with the HTTP status when there is
/// one.
pub(crate) fn detail(source: DetailSource, text: &str, http_status: Option<u16>) -> FailureDetail {
    FailureDetail {
        source,
        text: text.to_owned(),
        http_status,
        cut: false,
    }
}

/// Every code a failed turn has, with the detail a Harness would give it
/// (`None` where the Harness says nothing), in the plan's table order.
pub(crate) fn codes() -> Vec<(TurnFailure, Option<FailureDetail>)> {
    let mut codes = provider_codes();
    codes.extend(stop_codes());
    codes
}

/// The codes a provider's answer or the account decides.
fn provider_codes() -> Vec<(TurnFailure, Option<FailureDetail>)> {
    let provider = |text: &str, status| Some(detail(DetailSource::Provider, text, status));
    vec![
        (
            TurnFailure::NotSignedIn,
            provider("OAuth token has expired. Please run /login.", Some(401)),
        ),
        (
            TurnFailure::AccountBlocked,
            provider(
                "Your organization does not allow OAuth sign-in for Claude Code.",
                Some(403),
            ),
        ),
        (
            TurnFailure::Billing,
            provider(
                "Your credit balance is too low to access the API.",
                Some(402),
            ),
        ),
        (
            TurnFailure::RateLimit {
                resets_at: Some(NOW + ((60 + 42) * 60 + 10) * 1_000),
            },
            provider("Usage limit reached for the five hour window.", Some(429)),
        ),
        (
            TurnFailure::RateLimit { resets_at: None },
            provider("Rate limit exceeded.", Some(429)),
        ),
        (
            TurnFailure::ProviderUnavailable,
            provider("Overloaded. Please try again later.", Some(529)),
        ),
        (
            TurnFailure::Disconnected,
            Some(detail(
                DetailSource::Harness,
                "stream disconnected before completion",
                None,
            )),
        ),
        (
            TurnFailure::InvalidRequest,
            provider(
                "messages.4.content.0: image exceeds the 5 MB maximum.",
                Some(400),
            ),
        ),
        (
            TurnFailure::ModelUnavailable,
            provider("The model `claude-old-1` has been withdrawn.", Some(404)),
        ),
        (
            TurnFailure::ContextFull,
            provider(
                "Prompt is too long: 214380 tokens > 200000 maximum.",
                Some(400),
            ),
        ),
    ]
}

/// The codes the turn's own limits, the Harness and the process decide.
fn stop_codes() -> Vec<(TurnFailure, Option<FailureDetail>)> {
    vec![
        (
            TurnFailure::LimitReached {
                limit: Limit::Output,
            },
            None,
        ),
        (
            TurnFailure::LimitReached {
                limit: Limit::Turns,
            },
            None,
        ),
        (
            TurnFailure::LimitReached {
                limit: Limit::Spend,
            },
            None,
        ),
        (
            TurnFailure::LimitReached {
                limit: Limit::Attempts,
            },
            None,
        ),
        (
            TurnFailure::Refusal,
            Some(detail(
                DetailSource::Provider,
                "The model declined this request.",
                None,
            )),
        ),
        (
            TurnFailure::Cancelled {
                by: CancelledBy::Harness,
            },
            None,
        ),
        (
            TurnFailure::Cancelled {
                by: CancelledBy::Hook,
            },
            Some(detail(
                DetailSource::Harness,
                "pre-commit hook exited with status 1",
                None,
            )),
        ),
        (
            TurnFailure::Crash { exit: Some(101) },
            Some(detail(
                DetailSource::Stderr,
                "thread 'main' panicked at src/main.rs:41:9:\nindex out of bounds",
                None,
            )),
        ),
        (TurnFailure::Crash { exit: None }, None),
        (
            TurnFailure::Other,
            Some(detail(
                DetailSource::Harness,
                "sandbox error: operation not permitted",
                None,
            )),
        ),
        (TurnFailure::Interrupted, None),
    ]
}

/// A failed turn's entry for each of [`codes`]: turn `n` and sequence
/// `2n` for the n-th code, so each row stands after its own prompt's.
pub(crate) fn failure_entries() -> Vec<TimelineEntry> {
    codes()
        .into_iter()
        .zip(1_u32..)
        .map(|((failure, detail), turn)| {
            entry(
                u64::from(turn) * 2,
                turn,
                EntryKind::Failure { failure, detail },
            )
        })
        .collect()
}

/// Every notice Phase 23 adds, with its detail where it has one.
pub(crate) fn notices() -> Vec<(SessionNotice, Option<FailureDetail>)> {
    vec![
        (
            SessionNotice::CompactionFailed,
            Some(detail(
                DetailSource::Harness,
                "summary request timed out after 60 s",
                None,
            )),
        ),
        (
            SessionNotice::ConnectorDown {
                name: "Linear".to_owned(),
                trouble: ConnectorTrouble::Failed,
            },
            Some(detail(
                DetailSource::Harness,
                "connect ECONNREFUSED 127.0.0.1:8931",
                None,
            )),
        ),
        (
            SessionNotice::ConnectorDown {
                name: "Notion".to_owned(),
                trouble: ConnectorTrouble::NeedsSignIn,
            },
            None,
        ),
        (
            SessionNotice::HarnessWarning {
                source: WarningSource::Hook,
                name: Some("format-on-save".to_owned()),
            },
            Some(detail(
                DetailSource::Harness,
                "rustfmt: command not found",
                None,
            )),
        ),
        (
            SessionNotice::HarnessWarning {
                source: WarningSource::Extension,
                name: Some("~/.pi/extensions/notes.ts".to_owned()),
            },
            Some(detail(
                DetailSource::Harness,
                "TypeError: cannot read properties of undefined",
                None,
            )),
        ),
        (
            SessionNotice::HarnessWarning {
                source: WarningSource::Config,
                name: None,
            },
            Some(detail(
                DetailSource::Harness,
                "unknown key `approval_polcy` in config.toml",
                None,
            )),
        ),
        (
            SessionNotice::HarnessWarning {
                source: WarningSource::Harness,
                name: None,
            },
            None,
        ),
    ]
}

/// A notice's entry for each of [`notices`], from sequence `first`.
pub(crate) fn notice_entries(first: u64) -> Vec<TimelineEntry> {
    notices()
        .into_iter()
        .zip(first..)
        .map(|((notice, detail), seq)| entry(seq, 1, EntryKind::Notice { notice, detail }))
        .collect()
}

/// Every reason a Session's Harness didn't start or resume, with the detail
/// it would carry.
pub(crate) fn problems() -> Vec<SessionProblem> {
    let problem = |kind, text: Option<&str>, source| SessionProblem {
        kind,
        detail: text.map(|text| detail(source, text, None)),
    };
    let start = |cause| ProblemKind::StartFailed { cause };
    let resume = |reason| ProblemKind::ResumeFailed { reason };
    vec![
        problem(start(StartCause::NotSignedIn), None, DetailSource::Harness),
        problem(
            start(StartCause::Directory),
            Some("No such file or directory: /Users/me/repos/gone"),
            DetailSource::Harness,
        ),
        problem(
            start(StartCause::Program),
            Some("spawn claude ENOENT"),
            DetailSource::Harness,
        ),
        problem(
            start(StartCause::Unready { exit: Some(1) }),
            Some("error: unknown option '--resume-session-at'"),
            DetailSource::Stderr,
        ),
        problem(
            start(StartCause::Unready { exit: None }),
            Some("initialize timed out"),
            DetailSource::Harness,
        ),
        problem(resume(ResumeProblem::NotFound), None, DetailSource::Harness),
        problem(
            resume(ResumeProblem::Refused),
            Some("session file is locked by another process"),
            DetailSource::Harness,
        ),
    ]
}

/// Every live status: retrying with its attempt and countdown, retrying
/// with nothing known, compacting and not responding.
pub(crate) fn statuses() -> Vec<LiveStatus> {
    vec![
        LiveStatus::Retrying {
            attempt: Some(2),
            max_attempts: Some(10),
            next_at: Some(NOW + 8_000),
            detail: Some(detail(DetailSource::Provider, "Overloaded.", Some(529))),
        },
        LiveStatus::Retrying {
            attempt: None,
            max_attempts: None,
            next_at: None,
            detail: None,
        },
        LiveStatus::Compacting,
        LiveStatus::Unresponsive {
            since: NOW - 3 * 60_000,
        },
    ]
}

/// A Continue at reset armed by `by`, sending half a minute after the
/// reset of [`codes`]'s known rate limit.
pub(crate) fn armed(by: ContinueBy) -> ContinueAt {
    ContinueAt {
        at: NOW + (((60 + 42) * 60 + 10) + 30) * 1_000,
        by,
    }
}
