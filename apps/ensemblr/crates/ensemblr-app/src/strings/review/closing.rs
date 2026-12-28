//! What the merge dialog and its toast say of the further issues a
//! description's closing lines name (ADR 0300): one line per fate, its names
//! joined.

use ensemblr_core::review::closing::{ClosingFate, ClosingIssues, ClosingReason, MAX_CLOSING};

use crate::strings::tr_with;

/// The order the lines come in, the ones that close first; the failed ones
/// follow, a line for each reason.
const FATES: [ClosingFate; 6] = [
    ClosingFate::Completes,
    ClosingFate::AlreadyDone,
    ClosingFate::OutOfScope,
    ClosingFate::OverLimit,
    ClosingFate::Ambiguous,
    ClosingFate::NotFound,
];

/// Returns the lines of the merge summary for `further`: what the merge will
/// do, and what stays open and why.
pub(crate) fn planned(further: &ClosingIssues) -> Vec<String> {
    lines(further, false)
}

/// Returns the sentences of the post-merge toast for `further`: what the
/// merge did, and what stayed open and why.
pub(crate) fn done(further: &ClosingIssues) -> Vec<String> {
    lines(further, true)
}

/// Returns a line for each fate among `further`, one for each reason an issue
/// failed, and one for the issues only counted, worded for after the merge
/// when `merged`.
fn lines(further: &ClosingIssues, merged: bool) -> Vec<String> {
    let open = FATES
        .into_iter()
        .map(|fate| (fate, None, further.names(fate)));
    let failed = further
        .failures()
        .into_iter()
        .map(|(reason, names)| (ClosingFate::Failed, reason, names));
    let mut lines: Vec<String> = open
        .chain(failed)
        .filter(|(_, _, names)| !names.is_empty())
        .map(|(fate, reason, names)| line((fate, reason), names.join(", "), merged))
        .collect();
    if further.unnamed > 0 {
        lines.push(tr_with(
            "review-dialogs-closing-unnamed",
            &[("count", further.unnamed.into())],
        ));
    }
    lines
}

/// Returns the line that names the issues with `fate`, `names` being their
/// keys and `reason` why they failed, worded for after the merge when
/// `merged`.
fn line(
    (fate, reason): (ClosingFate, Option<ClosingReason>),
    names: String,
    merged: bool,
) -> String {
    let limit = u32::try_from(MAX_CLOSING).unwrap_or(u32::MAX);
    let names = ("names", names.into());
    let why = ("reason", why(reason).into());
    match fate {
        ClosingFate::Completes if merged => tr_with("review-dialogs-closing-closed", &[names]),
        ClosingFate::Completes => tr_with("review-dialogs-closing-closes", &[names]),
        ClosingFate::AlreadyDone => tr_with("review-dialogs-closing-already-done", &[names]),
        ClosingFate::OutOfScope => tr_with("review-dialogs-closing-out-of-scope", &[names]),
        ClosingFate::OverLimit => tr_with(
            "review-dialogs-closing-over-limit",
            &[("limit", limit.into()), names],
        ),
        ClosingFate::Ambiguous => tr_with("review-dialogs-closing-ambiguous", &[names]),
        ClosingFate::NotFound => tr_with("review-dialogs-closing-not-found", &[names]),
        ClosingFate::Failed if merged => tr_with("review-dialogs-closing-failed", &[names, why]),
        ClosingFate::Failed => tr_with("review-dialogs-closing-unread", &[names, why]),
    }
}

/// Returns the case of `review-dialogs-closing-why` that says `reason`.
fn why(reason: Option<ClosingReason>) -> &'static str {
    match reason {
        Some(ClosingReason::NotConnected) => "not-connected",
        Some(ClosingReason::SignInAgain) => "sign-in",
        Some(ClosingReason::Refused) => "refused",
        Some(ClosingReason::RateLimited) => "rate-limited",
        Some(ClosingReason::Unreachable) => "unreachable",
        Some(ClosingReason::Rejected) => "rejected",
        Some(ClosingReason::NoDoneState) => "no-done-state",
        Some(ClosingReason::TimedOut) => "timed-out",
        Some(ClosingReason::Unknown) | None => "other",
    }
}
