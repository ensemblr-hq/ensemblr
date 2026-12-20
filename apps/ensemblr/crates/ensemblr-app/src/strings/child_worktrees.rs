//! Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in
//! an Agents row says, its menu's items, what a refused merge back says, the
//! commands' dialogs, the Changes picker, and the failures the daemon answers
//! with.

use ensemblr_client::Failure;
use ensemblr_core::worktree::MergeRefusal;
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// A button's label: throws the child away, keeping a snapshot.
pub(crate) const DISCARD: Msg = msg("child-worktrees-discard");

/// A row menu's item: merges the row's worktree back into the root.
pub(crate) const ROW_MERGE: Msg = msg("child-worktrees-row-merge");

/// A row menu's item: throws the row's worktree away, after asking.
pub(crate) const ROW_DISCARD: Msg = msg("child-worktrees-row-discard");

/// A row menu's item: a terminal in the row's worktree.
pub(crate) const ROW_TERMINAL: Msg = msg("child-worktrees-row-terminal");

/// A row menu's item: shows the row's worktree folder.
pub(crate) const ROW_REVEAL: Msg = msg("child-worktrees-row-reveal");

/// Why a row menu's terminal can't open: the daemon hasn't said where the
/// worktree is.
pub(crate) const NO_FOLDER: Msg = msg("child-worktrees-no-folder");

/// Why a row menu's Reveal can't run: the folder is on another computer.
pub(crate) const FOLDER_ELSEWHERE: Msg = msg("child-worktrees-folder-elsewhere");

/// A mark's tooltip, its state line: the child that is cut and idle.
pub(crate) const MARK_IDLE: Msg = msg("child-worktrees-mark-idle");

/// A mark's state line: a Session works in the child.
pub(crate) const MARK_WORKING: Msg = msg("child-worktrees-mark-working");

/// A mark's state line: commits wait to merge, nothing runs.
pub(crate) const MARK_READY: Msg = msg("child-worktrees-mark-ready");

/// A mark's state line: the last merge back was refused for conflicts.
pub(crate) const MARK_CONFLICTS: Msg = msg("child-worktrees-mark-conflicts");

/// A mark's state line: merged back into the root.
pub(crate) const MARK_MERGED: Msg = msg("child-worktrees-mark-merged");

/// A mark's state line: discarded.
pub(crate) const MARK_DISCARDED: Msg = msg("child-worktrees-mark-discarded");

/// The confirm before a discard: its title.
pub(crate) fn discard_title(name: &str) -> String {
    tr_with("child-worktrees-discard-title", &[("name", name.into())])
}

/// The confirm before a discard: what happens to the work.
pub(crate) const DISCARD_BODY: Msg = msg("child-worktrees-discard-body");

/// The confirm's cancel button.
pub(crate) const CANCEL: Msg = msg("child-worktrees-cancel");

/// "3 ahead · 1 behind": nothing while neither count is known, a side at
/// zero left out, and "Level with the root" when both are zero.
pub(crate) fn drift(ahead: Option<u32>, behind: Option<u32>) -> Option<String> {
    if ahead.is_none() && behind.is_none() {
        return None;
    }
    let parts: Vec<String> = ahead
        .filter(|&n| n > 0)
        .map(|n| tr_with("child-worktrees-drift-ahead", &[("count", n.into())]))
        .into_iter()
        .chain(
            behind
                .filter(|&n| n > 0)
                .map(|n| tr_with("child-worktrees-drift-behind", &[("count", n.into())])),
        )
        .collect();
    Some(if parts.is_empty() {
        tr("child-worktrees-drift-level").to_owned()
    } else {
        parts.join(" · ")
    })
}

/// A mark's uncommitted files.
pub(crate) fn uncommitted(files: u32) -> String {
    tr_with("child-worktrees-uncommitted", &[("count", files.into())])
}

/// The most files a refusal lists before it says how many more there are.
pub(crate) const FILES_SHOWN: usize = 5;

/// What a refused merge back says, shown in its child's mark tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RefusalText {
    /// What went wrong and what to do, in a sentence or two.
    pub(crate) headline: String,
    /// The conflicting or dirty files, at most [`FILES_SHOWN`].
    pub(crate) files: Vec<String>,
    /// How many files the list leaves out; "and N more" when above zero.
    pub(crate) more: usize,
}

impl RefusalText {
    /// The line after the list, when it was cut.
    pub(crate) fn more_line(&self) -> Option<String> {
        (self.more > 0)
            .then(|| tr_with("child-worktrees-more-line", &[("count", self.more.into())]))
    }
}

/// `refusal` in plain words, with its files cut to [`FILES_SHOWN`].
pub(crate) fn refusal(refusal: &MergeRefusal) -> RefusalText {
    let (headline, files): (String, &[String]) = match refusal {
        MergeRefusal::GitTooOld => (tr("child-worktrees-refusal-git-too-old").to_owned(), &[]),
        MergeRefusal::RootDetached => (tr("child-worktrees-refusal-root-detached").to_owned(), &[]),
        MergeRefusal::ChildBusy { sessions } => (
            tr_with(
                "child-worktrees-refusal-child-busy",
                &[("count", sessions.len().into())],
            ),
            &[],
        ),
        MergeRefusal::ChildDirty { files } => {
            (tr("child-worktrees-refusal-child-dirty").to_owned(), files)
        }
        MergeRefusal::NothingToMerge => (
            tr("child-worktrees-refusal-nothing-to-merge").to_owned(),
            &[],
        ),
        MergeRefusal::Conflicts { files } => {
            (tr("child-worktrees-refusal-conflicts").to_owned(), files)
        }
        MergeRefusal::RootDirty { files } => {
            (tr("child-worktrees-refusal-root-dirty").to_owned(), files)
        }
        MergeRefusal::NotLive => (tr("child-worktrees-refusal-not-live").to_owned(), &[]),
    };
    RefusalText {
        headline,
        files: files.iter().take(FILES_SHOWN).cloned().collect(),
        more: files.len().saturating_sub(FILES_SHOWN),
    }
}

/// The new chat's dialog: its title.
pub(crate) const NEW_CHAT_TITLE: Msg = msg("child-worktrees-new-chat-title");

/// The new chat's dialog: its name field's note.
pub(crate) const NEW_CHAT_NOTE: Msg = msg("child-worktrees-new-chat-note");

/// The new chat's dialog: its button.
pub(crate) const NEW_CHAT_OK: Msg = msg("child-worktrees-new-chat-ok");

/// What a cut says when the root's uncommitted files stayed behind: the
/// child starts from the root's last commit.
pub(crate) fn cut_without(files: u32) -> String {
    tr_with("child-worktrees-cut-without", &[("count", files.into())])
}

/// The merge picker's title.
pub(crate) const MERGE_TITLE: Msg = msg("child-worktrees-merge-title");

/// The discard picker's title.
pub(crate) const DISCARD_PICK_TITLE: Msg = msg("child-worktrees-discard-pick-title");

/// The terminal picker's title.
pub(crate) const TERMINAL_PICK_TITLE: Msg = msg("child-worktrees-terminal-pick-title");

/// The reveal picker's title.
pub(crate) const REVEAL_PICK_TITLE: Msg = msg("child-worktrees-reveal-pick-title");

/// The pickers' note when the Workspace has no live child.
pub(crate) const NO_CHILDREN: Msg = msg("child-worktrees-no-children");

/// The worktree picker's tooltip, on All files and Changes.
pub(crate) const PICKER_TIP: Msg = msg("child-worktrees-picker-tip");

/// The worktree picker's entry and label for the root worktree.
pub(crate) const PICKER_ROOT: Msg = msg("child-worktrees-picker-root");

/// What a failure of phase 21 says.
pub(crate) fn failure(failure: &Failure) -> String {
    match failure {
        Failure::MergeRefused { refusal: why } => refusal(why).headline,
        Failure::WorktreeCutRefused { message } => tr_with(
            "child-worktrees-failure-cut-refused",
            &[("message", message.as_str().into())],
        ),
        Failure::WorktreeNotFound => tr("child-worktrees-failure-not-found").to_owned(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::worktree::MergeRefusal;

    use super::{drift, refusal, uncommitted};

    fn files(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("src/f{i}.rs")).collect()
    }

    #[test]
    fn drift_is_hidden_while_neither_count_is_known() {
        assert_eq!(drift(None, None), None);
        assert_eq!(
            drift(Some(3), Some(1)).as_deref(),
            Some("3 ahead · 1 behind")
        );
        assert_eq!(drift(Some(2), None).as_deref(), Some("2 ahead"));
        assert_eq!(drift(Some(2), Some(0)).as_deref(), Some("2 ahead"));
        assert_eq!(
            drift(Some(0), Some(0)).as_deref(),
            Some("Level with the root")
        );
    }

    #[test]
    fn uncommitted_files_agree_in_number() {
        assert_eq!(uncommitted(1), "1 uncommitted file");
        assert_eq!(uncommitted(4), "4 uncommitted files");
    }

    #[test]
    fn a_conflict_lists_five_files_then_says_how_many_more() {
        let text = refusal(&MergeRefusal::Conflicts { files: files(8) });
        assert_eq!(text.files, files(5));
        assert_eq!(text.more_line().as_deref(), Some("and 3 more"));
        assert!(text.headline.contains("nothing changed"));
    }

    #[test]
    fn a_short_list_is_shown_whole_without_a_more_line() {
        let text = refusal(&MergeRefusal::ChildDirty { files: files(2) });
        assert_eq!(text.files.len(), 2);
        assert_eq!(text.more_line(), None);
    }

    #[test]
    fn every_other_refusal_says_what_to_do() {
        let busy = refusal(&MergeRefusal::ChildBusy {
            sessions: vec![SessionId::from_uuid(uuid::Uuid::from_u128(1))],
        });
        assert!(busy.headline.starts_with("An agent still works"));
        assert!(refusal(&MergeRefusal::GitTooOld).headline.contains("2.38"));
        assert_eq!(
            refusal(&MergeRefusal::NothingToMerge).files,
            Vec::<String>::new()
        );
        assert!(refusal(&MergeRefusal::NotLive).headline.contains("already"));
        assert!(
            refusal(&MergeRefusal::RootDirty { files: files(1) })
                .headline
                .contains("root")
        );
    }
}
