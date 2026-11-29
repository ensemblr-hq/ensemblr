//! Words for the one-time Release cutover review.

use ensemblr_core::HarnessId;
use ensemblr_core::cutover::{CutoverSkipReason, CutoverVerdict, NotMigratedKind};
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
pub(crate) const ROLLBACK: Msg = msg("cutover-rollback");
pub(crate) const SOURCE: Msg = msg("cutover-source");
pub(crate) const DESTINATION: Msg = msg("cutover-destination");
pub(crate) const PROJECTS: Msg = msg("cutover-projects");
pub(crate) const WORKSPACES: Msg = msg("cutover-workspaces");
pub(crate) const SESSIONS: Msg = msg("cutover-sessions");
pub(crate) const SKIPPED: Msg = msg("cutover-skipped");
pub(crate) const NOT_MIGRATED: Msg = msg("cutover-not-migrated");
pub(crate) const ADOPT: Msg = msg("cutover-adopt");
/// A row's verdict once cutover ran.
pub(crate) const ADOPTED: Msg = msg("cutover-adopted");
pub(crate) const ALREADY_PRESENT: Msg = msg("cutover-already-present");
/// The summary's labels, read after their number: "3 will move".
pub(crate) const ALREADY_PRESENT_COUNT: Msg = msg("cutover-already-present-count");
pub(crate) const SKIPPED_COUNT: Msg = msg("cutover-skipped-count");
/// The summary's two rows: what the scan found, and what happens to it.
pub(crate) const FOUND: Msg = msg("cutover-found");
pub(crate) const OUTCOME: Msg = msg("cutover-outcome");
pub(crate) const NOT_MIGRATED_COUNT: Msg = msg("cutover-not-migrated-count");

/// The summary's label for the items cutover moves, in the plan's tense
/// before a run and the result's after it.
pub(crate) fn adopt_count(moved: bool) -> &'static str {
    if moved {
        tr("cutover-adopt-count-moved")
    } else {
        tr("cutover-adopt-count-will")
    }
}

/// The noun after a number of Projects in the summary.
pub(crate) fn project_count(count: usize) -> &'static str {
    if count == 1 {
        tr("cutover-project-one")
    } else {
        tr("cutover-project-other")
    }
}

/// The noun after a number of Workspaces in the summary.
pub(crate) fn workspace_count(count: usize) -> &'static str {
    if count == 1 {
        tr("cutover-workspace-one")
    } else {
        tr("cutover-workspace-other")
    }
}

/// The noun after a number of resumable Sessions in the summary.
pub(crate) fn session_count(count: usize) -> &'static str {
    if count == 1 {
        tr("cutover-session-one")
    } else {
        tr("cutover-session-other")
    }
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

/// The label for kinds of data that aren't moved and that Ensemblr 0.2 kept
/// no count of: how many kinds, never how many items.
pub(crate) fn not_counted_label(categories: usize) -> &'static str {
    if categories == 1 {
        tr("cutover-not-counted-one")
    } else {
        tr("cutover-not-counted-other")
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
    #[test]
    fn applied_counts_agree_with_their_nouns() {
        assert_eq!(
            super::applied(1, 1, 1),
            "Moved 1 Project, 1 Workspace and 1 resumable Session."
        );
        assert_eq!(
            super::applied(2, 3, 4),
            "Moved 2 Projects, 3 Workspaces and 4 resumable Sessions."
        );
    }

    #[test]
    fn summary_counts_agree_with_their_nouns() {
        assert_eq!(super::project_count(1), "Project");
        assert_eq!(super::project_count(2), "Projects");
        assert_eq!(super::workspace_count(1), "Workspace");
        assert_eq!(super::workspace_count(2), "Workspaces");
        assert_eq!(super::session_count(1), "resumable Session");
        assert_eq!(super::session_count(2), "resumable Sessions");
    }

    #[test]
    fn verdicts_use_the_result_tense_once_cutover_ran() {
        use ensemblr_core::cutover::CutoverVerdict;
        assert_eq!(super::verdict(&CutoverVerdict::Adopt, false), "Will move");
        assert_eq!(super::verdict(&CutoverVerdict::Adopt, true), "Moved");
        assert_eq!(
            super::verdict(&CutoverVerdict::AlreadyPresent, true),
            "Already present"
        );
        assert_eq!(super::adopt_count(false), "will move");
        assert_eq!(super::adopt_count(true), "moved");
    }

    #[test]
    fn an_unknown_legacy_count_never_reads_as_zero() {
        assert_eq!(super::observed_count(None), "Not counted in Ensemblr 0.2");
        assert_eq!(super::observed_count(Some(0)), "0 found in Ensemblr 0.2");
    }
}
