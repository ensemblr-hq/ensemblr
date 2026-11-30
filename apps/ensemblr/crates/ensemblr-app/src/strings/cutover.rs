//! Words for the one-time Release cutover review.

use ensemblr_core::HarnessId;
use ensemblr_core::cutover::{
    CutoverConfigSkipReason, CutoverSkipReason, CutoverVerdict, NotMigratedKind,
};
use ensemblr_lang::{Language, Msg};

use crate::strings::{catalogue, msg, tr, tr_with};

pub(crate) const TITLE: Msg = msg("cutover-title");
pub(crate) const CLOSE: Msg = msg("cutover-close");
pub(crate) const COPY_REPORT: Msg = msg("cutover-copy-report");
pub(crate) const RUN: Msg = msg("cutover-run");
/// Leaves a review with nothing left to run.
pub(crate) const DONE: Msg = msg("cutover-done");
pub(crate) const SCANNING: Msg = msg("cutover-scanning");
pub(crate) const APPLYING: Msg = msg("cutover-applying");
pub(crate) const READY: Msg = msg("cutover-ready");
pub(crate) const READY_DETAIL: Msg = msg("cutover-ready-detail");
pub(crate) const BLOCKED: Msg = msg("cutover-blocked");
pub(crate) const BLOCKED_DETAIL: Msg = msg("cutover-blocked-detail");
pub(crate) const EMPTY: Msg = msg("cutover-empty");
pub(crate) const EMPTY_DETAIL: Msg = msg("cutover-empty-detail");
pub(crate) const FAILED: Msg = msg("cutover-failed");
pub(crate) const APPLIED: Msg = msg("cutover-applied");
pub(crate) const REPEATED: Msg = msg("cutover-repeated");
pub(crate) const TRY_AGAIN: Msg = msg("cutover-try-again");
/// Why a ready plan can't run yet, beside its button.
pub(crate) const ONLY_RELEASE: Msg = msg("cutover-only-release");
pub(crate) const NOT_CONNECTED: Msg = msg("cutover-not-connected");
pub(crate) const PROJECTS: Msg = msg("cutover-projects");
pub(crate) const WORKSPACES: Msg = msg("cutover-workspaces");
pub(crate) const SESSIONS: Msg = msg("cutover-sessions");
pub(crate) const SKIPPED: Msg = msg("cutover-skipped");
pub(crate) const NOT_MIGRATED: Msg = msg("cutover-not-migrated");
pub(crate) const ADOPT: Msg = msg("cutover-adopt");
/// A row's verdict once cutover ran.
pub(crate) const ADOPTED: Msg = msg("cutover-adopted");
pub(crate) const ALREADY_PRESENT: Msg = msg("cutover-already-present");
pub(crate) const ROOT_TITLE: Msg = msg("cutover-root-title");
pub(crate) const ROOT_DETAIL: Msg = msg("cutover-root-detail");
pub(crate) const ENVIRONMENT_ROOT: Msg = msg("cutover-environment-root");
pub(crate) const BEFORE_APPLY: Msg = msg("cutover-before-apply");
pub(crate) const ROOT_AFTER_APPLY: Msg = msg("cutover-root-after-apply");
pub(crate) const ROOT_INTERRUPTED: Msg = msg("cutover-root-interrupted");
pub(crate) const FIXED_ROOT_RECOVERY: Msg = msg("cutover-fixed-root-recovery");
pub(crate) const CONFIRM_ROOT: Msg = msg("cutover-confirm-root");
pub(crate) const CHANGE_ROOT: Msg = msg("cutover-change-root");
pub(crate) const REVIEW_ROOT: Msg = msg("cutover-review-root");
pub(crate) const ROOT_MISSING: Msg = msg("cutover-root-missing");
pub(crate) const ROOT_CHANGED: Msg = msg("cutover-root-changed");
pub(crate) const EVIDENCE: Msg = msg("cutover-evidence");
pub(crate) const REVIEW_AGAIN: Msg = msg("cutover-review-again");
pub(crate) const DECLINE: Msg = msg("cutover-decline");
pub(crate) const DECLINE_TITLE: Msg = msg("cutover-decline-title");
pub(crate) const DECLINE_DETAIL: Msg = msg("cutover-decline-detail");
pub(crate) const DECLINE_CONFIRM: Msg = msg("cutover-decline-confirm");
pub(crate) const CANCEL: Msg = msg("cutover-cancel");
pub(crate) const SETTINGS: Msg = msg("cutover-settings");
pub(crate) const SETTINGS_SOURCE: Msg = msg("cutover-settings-source");
pub(crate) const SETTINGS_DESTINATION: Msg = msg("cutover-settings-destination");
pub(crate) const SETTINGS_SHARED: Msg = msg("cutover-settings-shared");
pub(crate) const SETTINGS_RUN_LATER: Msg = msg("cutover-settings-run-later");
pub(crate) const SETTINGS_IMPORTED: Msg = msg("cutover-settings-imported");
pub(crate) const SETTINGS_IMPORTED_DONE: Msg = msg("cutover-settings-imported-done");
pub(crate) const SETTINGS_SKIPPED_DONE: Msg = msg("cutover-settings-skipped-done");
pub(crate) const SETTINGS_KEPT: Msg = msg("cutover-settings-kept");
pub(crate) const SETTINGS_SKIPPED: Msg = msg("cutover-settings-skipped");

/// The localized explanation for leaving a settings entry with this `reason`.
pub(crate) fn config_skip(reason: CutoverConfigSkipReason) -> &'static str {
    config_skip_msg(reason).get()
}

/// The settings skip message for `reason`, before language selection.
fn config_skip_msg(reason: CutoverConfigSkipReason) -> Msg {
    match reason {
        CutoverConfigSkipReason::Managed => msg("cutover-settings-managed"),
        CutoverConfigSkipReason::Invalid => msg("cutover-settings-invalid"),
        CutoverConfigSkipReason::Conflict => msg("cutover-settings-conflict"),
    }
}

/// The English explanation of a settings skip `reason` for the copied report.
pub(crate) fn config_skip_english(reason: CutoverConfigSkipReason) -> &'static str {
    english(config_skip_msg(reason))
}

/// The review's localized totals for the Projects, Workspaces and Sessions found.
pub(crate) fn found(counts: crate::model::cutover::CutoverCounts) -> String {
    tr_with(
        "cutover-found-summary",
        &[
            ("projects", counts.projects.into()),
            ("workspaces", counts.workspaces.into()),
            ("sessions", counts.sessions.into()),
        ],
    )
}

/// The localized counts for the reviewed or applied outcomes.
pub(crate) fn outcome(counts: crate::model::cutover::CutoverCounts, moved: bool) -> String {
    tr_with(
        "cutover-outcome-summary",
        &[
            ("tense", if moved { "applied" } else { "review" }.into()),
            ("adopt", counts.adopt.into()),
            ("present", counts.already_present.into()),
            ("skipped", counts.skipped.into()),
            ("omitted", counts.not_migrated_known.into()),
            ("unknown", counts.not_migrated_uncounted.into()),
        ],
    )
}

/// The result sentence after a run, with each count's noun in its number.
pub(crate) fn applied(projects: u32, workspaces: u32, sessions: u32) -> String {
    tr_with(
        "cutover-applied-summary",
        &[
            ("projects", projects.into()),
            ("workspaces", workspaces.into()),
            ("sessions", sessions.into()),
        ],
    )
}

/// The name of a kind of data cutover doesn't move.
pub(crate) fn not_migrated(kind: NotMigratedKind) -> &'static str {
    not_migrated_msg(kind).get()
}

/// The message of the name of a kind of data cutover doesn't move.
fn not_migrated_msg(kind: NotMigratedKind) -> Msg {
    match kind {
        NotMigratedKind::Board => msg("cutover-not-migrated-board"),
        NotMigratedKind::Pins => msg("cutover-not-migrated-pins"),
        NotMigratedKind::ChatTabs => msg("cutover-not-migrated-chat-tabs"),
        NotMigratedKind::UiPreferences => msg("cutover-not-migrated-ui-preferences"),
    }
}

/// How many items of a kind Ensemblr 0.2 held, when it kept a count.
pub(crate) fn observed_count(count: Option<u64>) -> String {
    count.map_or_else(
        || tr("cutover-observed-unknown").to_owned(),
        |count| tr_with("cutover-observed-count", &[("count", count.into())]),
    )
}

/// Why an item is left in Ensemblr 0.2.
pub(crate) fn skip(reason: &CutoverSkipReason) -> &'static str {
    skip_msg(reason).get()
}

/// The message of the message saying why an item is left behind.
fn skip_msg(reason: &CutoverSkipReason) -> Msg {
    match reason {
        CutoverSkipReason::UnsafePath { .. } => msg("cutover-skip-unsafe-path"),
        CutoverSkipReason::Missing => msg("cutover-skip-missing"),
        CutoverSkipReason::NotDirectory => msg("cutover-skip-not-directory"),
        CutoverSkipReason::NotRepository => msg("cutover-skip-not-repository"),
        CutoverSkipReason::BrokenWorktree => msg("cutover-skip-broken-worktree"),
        CutoverSkipReason::BranchCollision => msg("cutover-skip-branch-collision"),
        CutoverSkipReason::SessionCollision => msg("cutover-skip-session-collision"),
        CutoverSkipReason::MalformedConfig => msg("cutover-skip-malformed-config"),
    }
}

/// A row's verdict: the plan before a run, what happened after one.
pub(crate) fn verdict(verdict: &CutoverVerdict, moved: bool) -> &'static str {
    match verdict {
        CutoverVerdict::Adopt if moved => ADOPTED.get(),
        CutoverVerdict::Adopt => ADOPT.get(),
        CutoverVerdict::AlreadyPresent => ALREADY_PRESENT.get(),
        CutoverVerdict::Skip { reason } => skip(reason),
    }
}

/// A Harness's display name.
pub(crate) fn harness(harness: HarnessId) -> &'static str {
    harness_msg(harness).get()
}

/// The message of a Harness's display name.
fn harness_msg(harness: HarnessId) -> Msg {
    match harness {
        HarnessId::ClaudeCode => msg("cutover-harness-claude-code"),
        HarnessId::Codex => msg("cutover-harness-codex"),
        HarnessId::Pi => msg("cutover-harness-pi"),
        HarnessId::Fake => msg("cutover-harness-fake"),
    }
}

/// The English text of `message`, for the report the user copies to
/// support, which stays English whatever language is on screen.
fn english(message: Msg) -> &'static str {
    catalogue()
        .text_in(Language::English, message.id())
        .unwrap_or(message.id())
}

/// Why an item is left in Ensemblr 0.2, in English, for the copied report.
pub(crate) fn skip_english(reason: &CutoverSkipReason) -> &'static str {
    english(skip_msg(reason))
}

/// A row's verdict in English, for the copied report.
pub(crate) fn verdict_english(verdict: &CutoverVerdict, moved: bool) -> &'static str {
    match verdict {
        CutoverVerdict::Adopt if moved => english(ADOPTED),
        CutoverVerdict::Adopt => english(ADOPT),
        CutoverVerdict::AlreadyPresent => english(ALREADY_PRESENT),
        CutoverVerdict::Skip { reason } => skip_english(reason),
    }
}

/// A Harness's display name in English, for the copied report.
pub(crate) fn harness_english(harness: HarnessId) -> &'static str {
    english(harness_msg(harness))
}

/// The name of a kind of data cutover doesn't move, in English, for the
/// copied report.
pub(crate) fn not_migrated_english(kind: NotMigratedKind) -> &'static str {
    english(not_migrated_msg(kind))
}

/// How many items of a kind Ensemblr 0.2 held, in English, for the copied
/// report.
pub(crate) fn observed_count_english(count: Option<u64>) -> String {
    count.map_or_else(
        || english(msg("cutover-observed-unknown")).to_owned(),
        |count| {
            catalogue()
                .text_with_in(
                    Language::English,
                    "cutover-observed-count",
                    &[("count", count.into())],
                )
                .unwrap_or_default()
        },
    )
}

/// A skipped item 0.2's files don't name.
pub(crate) const UNREADABLE_ITEM: Msg = msg("cutover-unreadable-item");

#[cfg(test)]
mod tests {
    use super::{CutoverVerdict, Language, observed_count_english, verdict_english};
    use crate::strings::catalogue;

    /// The English summary inflects every type of adopted item.
    #[test]
    fn applied_counts_agree_with_their_nouns() {
        let rendered = |projects: u32, workspaces: u32, sessions: u32| {
            catalogue()
                .text_with_in(
                    Language::English,
                    "cutover-applied-summary",
                    &[
                        ("projects", projects.into()),
                        ("workspaces", workspaces.into()),
                        ("sessions", sessions.into()),
                    ],
                )
                .unwrap()
        };
        assert_eq!(
            rendered(1, 1, 1),
            "Added 1 Project, 1 Workspace and 1 resumable Session."
        );
        assert_eq!(
            rendered(2, 3, 4),
            "Added 2 Projects, 3 Workspaces and 4 resumable Sessions."
        );
    }

    /// The copied report keeps known and unknown counts and actual decisions distinct.
    #[test]
    fn report_words_distinguish_verdicts_and_unknown_counts() {
        assert_eq!(
            verdict_english(&CutoverVerdict::Adopt, false),
            "Will be added"
        );
        assert_eq!(verdict_english(&CutoverVerdict::Adopt, true), "Added");
        assert_eq!(
            verdict_english(&CutoverVerdict::AlreadyPresent, true),
            "Already present"
        );
        assert_eq!(observed_count_english(None), "Not counted in Ensemblr 0.2");
        assert_eq!(observed_count_english(Some(0)), "0 found in Ensemblr 0.2");
    }
}
