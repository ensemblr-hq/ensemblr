//! The right panel's words: its tabs, All files, Changes and Go to File.
//! The Agents tab's are in `agents`.

use ensemblr_client::{ChangesProblem, CommitInfo, GitOperation};
use ensemblr_core::review::ChangeStatus;

use crate::model::review::PanelTab;
use crate::model::review::changes::Group;

/// A tab's name.
pub(crate) const fn tab(tab: PanelTab) -> &'static str {
    let [agents, files, changes, checks] = crate::strings::shell::RIGHT_PANEL_TABS;
    match tab {
        PanelTab::Agents => agents,
        PanelTab::AllFiles => files,
        PanelTab::Changes => changes,
        PanelTab::Checks => checks,
    }
}

/// The source menu's first two items.
pub(crate) const ALL_CHANGES: &str = "All changes";
/// The uncommitted changes, as the source menu names them.
pub(crate) const UNCOMMITTED: &str = "Uncommitted changes";
/// The source menu's group of commits.
pub(crate) const COMMITS: &str = "Commits";

/// A commit in the source menu: its first line, cut short.
pub(crate) fn commit(commit: &CommitInfo) -> String {
    const MOST: usize = 56;
    let short: String = commit.id.to_string().chars().take(7).collect();
    let subject: String = commit.subject.chars().take(MOST).collect();
    let cut = if commit.subject.chars().count() > MOST {
        "…"
    } else {
        ""
    };
    format!("{short} {subject}{cut}")
}

/// The uncommitted changes, on the strip's chip that leaves them.
pub(crate) const UNCOMMITTED_SHORT: &str = "Uncommitted";
/// The source menu's button.
pub(crate) const CHOOSE_SOURCE: &str = "Choose changes to show";
/// The chip that goes back to All changes.
pub(crate) const SHOW_ALL: &str = "Show all changes";
/// The grouping toggle, while the list is flat.
pub(crate) const GROUP_BY_FOLDER: &str = "Group by folder";
/// The grouping toggle, while the list is by folder.
pub(crate) const SHOW_AS_LIST: &str = "Show as a list";
/// The Agents tab's toggle, while closed agents are hidden.
pub(crate) const SHOW_CLOSED_AGENTS: &str = "Show closed agents";
/// The Agents tab's toggle, while closed agents show.
pub(crate) const HIDE_CLOSED_AGENTS: &str = "Hide closed agents";
/// A row's Viewed toggle, by what clicking it does.
pub(crate) const fn mark_viewed(viewed: bool) -> &'static str {
    if viewed {
        "Mark not viewed"
    } else {
        "Mark viewed"
    }
}

/// A group's heading.
pub(crate) const fn group(group: Group) -> &'static str {
    match group {
        Group::Conflicts => "Conflicts",
        Group::Changes => "Changes",
    }
}

/// A status's letter, which carries it without colour (DL §2.3).
pub(crate) const fn letter(status: &ChangeStatus) -> &'static str {
    match status {
        ChangeStatus::Added => "A",
        ChangeStatus::Untracked => "U",
        ChangeStatus::Modified => "M",
        ChangeStatus::Deleted => "D",
        ChangeStatus::Renamed { .. } => "R",
        ChangeStatus::Conflicted => "!",
    }
}

/// A Changes row's accessible name: the file and its status in words.
pub(crate) fn file_label(name: &str, status: &ChangeStatus) -> String {
    format!("{name}, {}", self::status(status))
}

/// A status in words: the letter's tooltip and accessible name.
pub(crate) const fn status(status: &ChangeStatus) -> &'static str {
    match status {
        ChangeStatus::Added => "Added",
        ChangeStatus::Untracked => "Untracked",
        ChangeStatus::Modified => "Modified",
        ChangeStatus::Deleted => "Deleted",
        ChangeStatus::Renamed { .. } => "Renamed",
        ChangeStatus::Conflicted => "Conflicted",
    }
}

/// The banner of a stopped operation.
pub(crate) const fn operation(operation: GitOperation) -> &'static str {
    match operation {
        GitOperation::Merge => "A merge stopped on conflicts.",
        GitOperation::Rebase => "A rebase stopped on conflicts.",
        GitOperation::CherryPick => "A cherry-pick stopped on conflicts.",
        GitOperation::Revert => "A revert stopped on conflicts.",
    }
}

/// What the banner offers.
pub(crate) const OPERATION_NEXT: &str =
    "Resolve the conflicts to continue it, or ask the agent to.";

/// Why the list isn't the whole of what was asked.
pub(crate) const fn degraded(problem: ChangesProblem) -> &'static str {
    match problem {
        ChangesProblem::NoBase => "No base branch is known, so these are the uncommitted changes.",
        ChangesProblem::Unreadable => {
            "Ensemblr couldn't read the repository; this is the last list."
        }
    }
}

/// No changes in the source shown: the title and its line.
pub(crate) const NO_CHANGES: (&str, &str) = ("No changes yet", "Edits show here as they're made.");
/// No uncommitted changes: the title and its line.
pub(crate) const NOTHING_UNCOMMITTED: (&str, &str) =
    ("Nothing uncommitted", "Everything is in a commit.");
/// The list is on its way.
pub(crate) const LOADING: &str = "Reading the changes…";

/// A folder's unlisted rest.
pub(crate) fn more(count: u32) -> String {
    format!("{count} more")
}

/// A large folder: it doesn't open by itself.
pub(crate) const LARGE: &str = "Large folder. Open to list it.";
/// The worktree's first page is on its way.
pub(crate) const LISTING: &str = "Listing…";
/// An empty worktree.
pub(crate) const EMPTY_WORKTREE: &str = "This worktree is empty.";

/// Go to File's field.
pub(crate) const SEARCH_PLACEHOLDER: &str = "Go to file";
/// All files' tool, which opens Go to File.
pub(crate) const GO_TO_FILE: &str = "Go to file";
/// Nothing matched.
pub(crate) const NO_MATCH: &str = "No file matches.";
/// The index is still being built.
pub(crate) const INDEXING: &str = "Still indexing the worktree; more may match soon.";
/// What Go to File's keys do: `↵ opens · ⌘↵ attaches to the chat`.
pub(crate) fn search_hint() -> String {
    use crate::strings::commands::chord;
    format!(
        "{} opens \u{b7} {} attaches to the chat",
        chord("enter"),
        chord("secondary-enter")
    )
}

/// The panel with nothing to show: no Workspace.
pub(crate) const NO_WORKSPACE: &str = "Select a Workspace to review its changes.";

#[cfg(test)]
mod tests {
    use ensemblr_client::CommitInfo;
    use ensemblr_core::review::CommitId;

    use super::commit;

    #[test]
    fn a_commit_is_its_short_id_and_first_line() {
        let info = CommitInfo {
            id: CommitId::from_bytes([0xab; 20]),
            subject: "Lay out the diff rows in core so the daemon and the app share them"
                .to_owned(),
            author: "Philipp".to_owned(),
            at: 0,
        };
        let text = commit(&info);
        assert!(text.starts_with("ababab"));
        assert!(text.ends_with('…'));
    }
}
