//! Words for the one-time Release cutover review.

use ensemblr_core::HarnessId;
use ensemblr_core::cutover::{CutoverSkipReason, CutoverVerdict, NotMigratedKind};

pub(crate) const TITLE: &str = "Move from Ensemblr 0.2";
pub(crate) const CLOSE: &str = "Close";
pub(crate) const COPY_REPORT: &str = "Copy report";
pub(crate) const RUN: &str = "Run cutover";
/// Leaves a review with nothing left to run.
pub(crate) const DONE: &str = "Done";
pub(crate) const SCANNING: &str = "Checking the existing installation…";
pub(crate) const APPLYING: &str = "Moving the reviewed items…";
pub(crate) const READY: &str = "Ready to move";
pub(crate) const READY_DETAIL: &str = "Review every item below. Run cutover applies this exact plan. If the source changes, Ensemblr stops before writing.";
pub(crate) const BLOCKED: &str = "Quit Ensemblr 0.2 before continuing.";
pub(crate) const BLOCKED_DETAIL: &str =
    "Ensemblr will check again after the older app and its daemon have stopped.";
pub(crate) const EMPTY: &str = "Nothing to move";
pub(crate) const EMPTY_DETAIL: &str =
    "No Projects, Workspaces or resumable Sessions were found in the Ensemblr 0.2 folders.";
pub(crate) const FAILED: &str = "Ensemblr couldn't check the existing installation.";
pub(crate) const APPLIED: &str = "Cutover complete";
pub(crate) const REPEATED: &str = "Everything was already in place";
pub(crate) const TRY_AGAIN: &str = "Check again";
/// Why a ready plan can't run yet, beside its button.
pub(crate) const ONLY_RELEASE: &str = "Only a Release build can run cutover.";
pub(crate) const NOT_CONNECTED: &str = "Waiting for Ensemblr's daemon.";
pub(crate) const ROLLBACK: &str = "Ensemblr 0.2's files are still where they were. To go back, quit this Ensemblr and reopen 0.2.";
pub(crate) const SOURCE: &str = "Ensemblr 0.2";
pub(crate) const DESTINATION: &str = "Release";
pub(crate) const PROJECTS: &str = "Projects";
pub(crate) const WORKSPACES: &str = "Workspaces";
pub(crate) const SESSIONS: &str = "Resumable Sessions";
pub(crate) const SKIPPED: &str = "Left in Ensemblr 0.2";
pub(crate) const NOT_MIGRATED: &str = "Not moved";
pub(crate) const ADOPT: &str = "Will move";
/// A row's verdict once cutover ran.
pub(crate) const ADOPTED: &str = "Moved";
pub(crate) const ALREADY_PRESENT: &str = "Already present";
/// The summary's labels, read after their number: "3 will move".
pub(crate) const ALREADY_PRESENT_COUNT: &str = "already present";
pub(crate) const SKIPPED_COUNT: &str = "left in 0.2";
/// The summary's two rows: what the scan found, and what happens to it.
pub(crate) const FOUND: &str = "Found";
pub(crate) const OUTCOME: &str = "Outcome";
pub(crate) const NOT_MIGRATED_COUNT: &str = "not moved";

/// The summary's label for the items cutover moves, in the plan's tense
/// before a run and the result's after it.
pub(crate) const fn adopt_count(moved: bool) -> &'static str {
    if moved { "moved" } else { "will move" }
}

pub(crate) const fn project_count(count: usize) -> &'static str {
    if count == 1 { "Project" } else { "Projects" }
}

pub(crate) const fn workspace_count(count: usize) -> &'static str {
    if count == 1 {
        "Workspace"
    } else {
        "Workspaces"
    }
}

pub(crate) const fn session_count(count: usize) -> &'static str {
    if count == 1 {
        "resumable Session"
    } else {
        "resumable Sessions"
    }
}

pub(crate) fn applied(projects: u32, workspaces: u32, sessions: u32) -> String {
    let project = if projects == 1 { "Project" } else { "Projects" };
    let workspace = if workspaces == 1 {
        "Workspace"
    } else {
        "Workspaces"
    };
    let session = if sessions == 1 {
        "resumable Session"
    } else {
        "resumable Sessions"
    };
    format!("Moved {projects} {project}, {workspaces} {workspace} and {sessions} {session}.")
}

pub(crate) const fn not_migrated(kind: NotMigratedKind) -> &'static str {
    match kind {
        NotMigratedKind::Board => "Board columns and ordering",
        NotMigratedKind::Pins => "Pinned Workspaces",
        NotMigratedKind::ChatTabs => "Open Chat tabs and their order",
        NotMigratedKind::UiPreferences => "Window and interface preferences",
    }
}

pub(crate) const fn not_counted_label(categories: usize) -> &'static str {
    // Kinds of data that aren't moved and that Ensemblr 0.2 kept no count
    // of: how many kinds, never how many items.
    if categories == 1 {
        "more kind not moved, count unknown"
    } else {
        "more kinds not moved, counts unknown"
    }
}

pub(crate) fn observed_count(count: Option<u64>) -> String {
    count.map_or_else(
        || "Not counted in Ensemblr 0.2".to_owned(),
        |count| format!("{count} found in Ensemblr 0.2"),
    )
}

pub(crate) const fn skip(reason: &CutoverSkipReason) -> &'static str {
    match reason {
        CutoverSkipReason::UnsafePath { .. } => "Unsafe path",
        CutoverSkipReason::Missing => "Path no longer exists",
        CutoverSkipReason::NotDirectory => "Expected a folder",
        CutoverSkipReason::NotRepository => "No supported Git repository",
        CutoverSkipReason::BrokenWorktree => "Broken Git worktree",
        CutoverSkipReason::BranchCollision => "Branch already used by another Workspace",
        CutoverSkipReason::SessionCollision => "Session already belongs to another Workspace",
        CutoverSkipReason::MalformedConfig => "Config could not be read safely",
    }
}

/// A row's verdict: the plan before a run, what happened after one.
pub(crate) const fn verdict(verdict: &CutoverVerdict, moved: bool) -> &'static str {
    match verdict {
        CutoverVerdict::Adopt if moved => ADOPTED,
        CutoverVerdict::Adopt => ADOPT,
        CutoverVerdict::AlreadyPresent => ALREADY_PRESENT,
        CutoverVerdict::Skip { reason } => skip(reason),
    }
}

pub(crate) const fn harness(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::ClaudeCode => "Claude Code",
        HarnessId::Codex => "Codex",
        HarnessId::Pi => "Pi",
        HarnessId::Fake => "Test agent",
    }
}

/// A skipped item 0.2's files don't name.
pub(crate) const UNREADABLE_ITEM: &str = "Unreadable item";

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
