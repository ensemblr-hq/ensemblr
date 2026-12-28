//! What the merge dialog and its toast say of the further issues a
//! description's closing lines name (ADR 0300): one line per fate, its names
//! joined.

use ensemblr_core::review::closing::{ClosingFate, ClosingIssues, MAX_CLOSING};

use crate::strings::tr_with;

/// The order the lines come in, the ones that close first.
const FATES: [ClosingFate; 7] = [
    ClosingFate::Completes,
    ClosingFate::AlreadyDone,
    ClosingFate::OutOfScope,
    ClosingFate::OverLimit,
    ClosingFate::Ambiguous,
    ClosingFate::NotFound,
    ClosingFate::Failed,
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

/// Returns a line for each fate among `further`, and one for the issues only
/// counted, worded for after the merge when `merged`.
fn lines(further: &ClosingIssues, merged: bool) -> Vec<String> {
    let mut lines: Vec<String> = FATES
        .into_iter()
        .filter_map(|fate| {
            let names = further.names(fate);
            (!names.is_empty()).then(|| line(fate, names.join(", "), merged))
        })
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
/// keys, worded for after the merge when `merged`.
fn line(fate: ClosingFate, names: String, merged: bool) -> String {
    let limit = u32::try_from(MAX_CLOSING).unwrap_or(u32::MAX);
    let names = ("names", names.into());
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
        ClosingFate::Failed if merged => tr_with("review-dialogs-closing-failed", &[names]),
        ClosingFate::Failed => tr_with("review-dialogs-closing-unread", &[names]),
    }
}
