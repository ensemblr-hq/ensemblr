//! The right panel's words: its tabs, All files, Changes and Go to File.
//! The Agents tab's are in `agents`.

use ensemblr_client::{ChangesProblem, CommitInfo, GitOperation};
use ensemblr_core::review::{ChangeStatus, CommitId};
use ensemblr_lang::Msg;

use crate::model::review::PanelTab;
use crate::model::review::changes::Group;
use crate::strings::{msg, tr, tr_with};

/// A tab's name.
pub(crate) fn tab(tab: PanelTab) -> &'static str {
    let [agents, files, changes, checks] = crate::strings::shell::RIGHT_PANEL_TABS;
    match tab {
        PanelTab::Agents => agents.into(),
        PanelTab::AllFiles => files.into(),
        PanelTab::Changes => changes.into(),
        PanelTab::Checks => checks.into(),
    }
}

/// The source menu's first two items.
pub(crate) const ALL_CHANGES: Msg = msg("review-panel-all-changes");
/// The uncommitted changes, as the source menu names them.
pub(crate) const UNCOMMITTED: Msg = msg("review-panel-uncommitted");
/// The source menu's group of commits.
pub(crate) const COMMITS: Msg = msg("review-panel-commits");

/// A commit's short id, on its chip and as its badge in the source menu.
pub(crate) fn commit_id(commit: CommitId) -> String {
    commit.to_string().chars().take(7).collect()
}

/// A commit in the source menu: its first line, cut short.
pub(crate) fn commit_subject(commit: &CommitInfo) -> String {
    const MOST: usize = 56;
    let subject: String = commit.subject.chars().take(MOST).collect();
    let cut = if commit.subject.chars().count() > MOST {
        "…"
    } else {
        ""
    };
    format!("{subject}{cut}")
}

/// The uncommitted changes, on the strip's chip that leaves them.
pub(crate) const UNCOMMITTED_SHORT: Msg = msg("review-panel-uncommitted-short");
/// The source menu's button.
pub(crate) const CHOOSE_SOURCE: Msg = msg("review-panel-choose-source");
/// The chip that goes back to All changes.
pub(crate) const SHOW_ALL: Msg = msg("review-panel-show-all");
/// The grouping toggle, while the list is flat.
pub(crate) const GROUP_BY_FOLDER: Msg = msg("review-panel-group-by-folder");
/// The grouping toggle, while the list is by folder.
pub(crate) const SHOW_AS_LIST: Msg = msg("review-panel-show-as-list");
/// The Agents tab's toggle, while closed agents are hidden.
pub(crate) const SHOW_CLOSED_AGENTS: Msg = msg("review-panel-show-closed-agents");
/// The Agents tab's toggle, while closed agents show.
pub(crate) const HIDE_CLOSED_AGENTS: Msg = msg("review-panel-hide-closed-agents");
/// The same toggle on the island, beside how many are closed: hides them.
pub(crate) const HIDE: Msg = msg("review-panel-hide");
/// The same toggle on the island: shows them.
pub(crate) const SHOW: Msg = msg("review-panel-show");
/// How many agents are closed, on the island.
pub(crate) fn closed_agents(count: usize) -> String {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    tr_with("review-panel-closed-agents", &[("count", count.into())])
}
/// A row's Viewed toggle, by what clicking it does.
pub(crate) fn mark_viewed(viewed: bool) -> &'static str {
    if viewed {
        tr("review-panel-mark-not-viewed")
    } else {
        tr("review-panel-mark-viewed")
    }
}

/// A group's heading.
pub(crate) fn group(group: Group) -> &'static str {
    match group {
        Group::Conflicts => tr("review-panel-group-conflicts"),
        Group::Changes => tr("review-panel-group-changes"),
    }
}

/// A status's letter, which carries it without colour (DL §2.3).
pub(crate) fn letter(status: &ChangeStatus) -> &'static str {
    match status {
        ChangeStatus::Added => tr("review-panel-letter-added"),
        ChangeStatus::Untracked => tr("review-panel-letter-untracked"),
        ChangeStatus::Modified => tr("review-panel-letter-modified"),
        ChangeStatus::Deleted => tr("review-panel-letter-deleted"),
        ChangeStatus::Renamed { .. } => tr("review-panel-letter-renamed"),
        ChangeStatus::Conflicted => tr("review-panel-letter-conflicted"),
    }
}

/// A Changes row's accessible name: the file and its status in words.
pub(crate) fn file_label(name: &str, status: &ChangeStatus) -> String {
    tr_with(
        "review-panel-file-label",
        &[
            ("name", name.into()),
            ("status", self::status(status).into()),
        ],
    )
}

/// A status in words: the letter's tooltip and accessible name.
pub(crate) fn status(status: &ChangeStatus) -> &'static str {
    match status {
        ChangeStatus::Added => tr("review-panel-status-added"),
        ChangeStatus::Untracked => tr("review-panel-status-untracked"),
        ChangeStatus::Modified => tr("review-panel-status-modified"),
        ChangeStatus::Deleted => tr("review-panel-status-deleted"),
        ChangeStatus::Renamed { .. } => tr("review-panel-status-renamed"),
        ChangeStatus::Conflicted => tr("review-panel-status-conflicted"),
    }
}

/// The banner of a stopped operation.
pub(crate) fn operation(operation: GitOperation) -> &'static str {
    match operation {
        GitOperation::Merge => tr("review-panel-operation-merge"),
        GitOperation::Rebase => tr("review-panel-operation-rebase"),
        GitOperation::CherryPick => tr("review-panel-operation-cherry-pick"),
        GitOperation::Revert => tr("review-panel-operation-revert"),
    }
}

/// What the banner offers.
pub(crate) const OPERATION_NEXT: Msg = msg("review-panel-operation-next");

/// Why the list isn't the whole of what was asked.
pub(crate) fn degraded(problem: ChangesProblem) -> &'static str {
    match problem {
        ChangesProblem::NoBase => tr("review-panel-degraded-no-base"),
        ChangesProblem::Unreadable => tr("review-panel-degraded-unreadable"),
    }
}

/// No changes in the source shown: the title and its line.
pub(crate) const NO_CHANGES: (Msg, Msg) = (
    msg("review-panel-no-changes-title"),
    msg("review-panel-no-changes-line"),
);
/// No uncommitted changes: the title and its line.
pub(crate) const NOTHING_UNCOMMITTED: (Msg, Msg) = (
    msg("review-panel-nothing-uncommitted-title"),
    msg("review-panel-nothing-uncommitted-line"),
);
/// The list is on its way.
pub(crate) const LOADING: Msg = msg("review-panel-loading");

/// A folder's unlisted rest.
pub(crate) fn more(count: u32) -> String {
    tr_with("review-panel-more", &[("count", count.into())])
}

/// A large folder: it doesn't open by itself.
pub(crate) const LARGE: Msg = msg("review-panel-large");
/// The worktree's first page is on its way.
pub(crate) const LISTING: Msg = msg("review-panel-listing");
/// An open folder that holds nothing.
pub(crate) const EMPTY_FOLDER: Msg = msg("review-panel-empty-folder");
/// An empty worktree.
pub(crate) const EMPTY_WORKTREE: Msg = msg("review-panel-empty-worktree");

/// Go to File's field.
pub(crate) const SEARCH_PLACEHOLDER: Msg = msg("review-panel-search-placeholder");
/// All files' tool, which opens Go to File.
pub(crate) const GO_TO_FILE: Msg = msg("review-panel-go-to-file");
/// Nothing matched.
pub(crate) const NO_MATCH: Msg = msg("review-panel-no-match");
/// The index is still being built.
pub(crate) const INDEXING: Msg = msg("review-panel-indexing");
/// What Go to File's keys do: `↵ opens · ⌘↵ attaches to the chat`.
pub(crate) fn search_hint() -> String {
    use crate::strings::commands::chord;
    tr_with(
        "review-panel-search-hint",
        &[
            ("open", chord("enter").into()),
            ("attach", chord("secondary-enter").into()),
        ],
    )
}

/// The panel with nothing to show: no Workspace.
pub(crate) const NO_WORKSPACE: Msg = msg("review-panel-no-workspace");

#[cfg(test)]
mod tests {
    use ensemblr_client::CommitInfo;
    use ensemblr_core::review::CommitId;

    use super::{commit_id, commit_subject};

    #[test]
    fn a_commit_is_its_short_id_and_its_first_line_cut_short() {
        let info = CommitInfo {
            id: CommitId::from_bytes([0xab; 20]),
            subject: "Lay out the diff rows in core so the daemon and the app share them"
                .to_owned(),
            author: "Ada Moreau".to_owned(),
            at: 0,
        };
        assert_eq!(commit_id(info.id), "abababa");
        let subject = commit_subject(&info);
        assert!(subject.starts_with("Lay out"));
        assert!(subject.ends_with('…'));
    }
}
