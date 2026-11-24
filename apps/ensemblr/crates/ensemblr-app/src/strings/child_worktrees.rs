//! Child worktrees' words (phase 21, ADR 0205, 0206, 0208): what the mark in
//! an Agents row says, its menu's items, what a refused merge back says, the
//! commands' dialogs, the Changes picker, and the failures the daemon answers
//! with.

use ensemblr_client::Failure;
use ensemblr_core::worktree::MergeRefusal;

/// A button's label: throws the child away, keeping a snapshot.
pub(crate) const DISCARD: &str = "Discard";

/// A row menu's item: merges the row's worktree back into the root.
pub(crate) const ROW_MERGE: &str = "Merge Back";

/// A row menu's item: throws the row's worktree away, after asking.
pub(crate) const ROW_DISCARD: &str = "Discard Worktree…";

/// A row menu's item: a terminal in the row's worktree.
pub(crate) const ROW_TERMINAL: &str = "Open Terminal Here";

/// A row menu's item: shows the row's worktree folder.
pub(crate) const ROW_REVEAL: &str = "Reveal Folder";

/// Why a row menu's terminal can't open: the daemon hasn't said where the
/// worktree is.
pub(crate) const NO_FOLDER: &str = "This worktree's folder isn't known yet";

/// Why a row menu's Reveal can't run: the folder is on another computer.
pub(crate) const FOLDER_ELSEWHERE: &str = "This worktree's folder is on another computer";

/// A mark's tooltip, its state line: the child that is cut and idle.
pub(crate) const MARK_IDLE: &str = "Nothing runs here and nothing is ahead of the root";

/// A mark's state line: a Session works in the child.
pub(crate) const MARK_WORKING: &str = "An agent works here";

/// A mark's state line: commits wait to merge, nothing runs.
pub(crate) const MARK_READY: &str = "Ready to merge";

/// A mark's state line: the last merge back was refused for conflicts.
pub(crate) const MARK_CONFLICTS: &str = "The last merge back conflicted";

/// A mark's state line: merged back into the root.
pub(crate) const MARK_MERGED: &str = "Merged into the root";

/// A mark's state line: discarded.
pub(crate) const MARK_DISCARDED: &str = "Discarded";

/// The confirm before a discard: its title.
pub(crate) fn discard_title(name: &str) -> String {
    format!("Discard {name}?")
}

/// The confirm before a discard: what happens to the work.
pub(crate) const DISCARD_BODY: &str = "Its Sessions close and its worktree is removed. \
     The work stays in git as a snapshot ref, so nothing is lost.";

/// The confirm's cancel button.
pub(crate) const CANCEL: &str = "Cancel";

/// "3 ahead · 1 behind": nothing while neither count is known, a side at
/// zero left out, and "Level with the root" when both are zero.
pub(crate) fn drift(ahead: Option<u32>, behind: Option<u32>) -> Option<String> {
    if ahead.is_none() && behind.is_none() {
        return None;
    }
    let parts: Vec<String> = ahead
        .filter(|&n| n > 0)
        .map(|n| format!("{n} ahead"))
        .into_iter()
        .chain(behind.filter(|&n| n > 0).map(|n| format!("{n} behind")))
        .collect();
    Some(if parts.is_empty() {
        "Level with the root".to_owned()
    } else {
        parts.join(" · ")
    })
}

/// A mark's uncommitted files.
pub(crate) fn uncommitted(files: u32) -> String {
    match files {
        1 => "1 uncommitted file".to_owned(),
        n => format!("{n} uncommitted files"),
    }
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
        (self.more > 0).then(|| format!("and {} more", self.more))
    }
}

/// `refusal` in plain words, with its files cut to [`FILES_SHOWN`].
pub(crate) fn refusal(refusal: &MergeRefusal) -> RefusalText {
    let (headline, files): (String, &[String]) = match refusal {
        MergeRefusal::GitTooOld => (
            "Merging back needs git 2.38 or newer, and the git on this computer is older."
                .to_owned(),
            &[],
        ),
        MergeRefusal::RootDetached => (
            "The root worktree isn't on a branch. Check a branch out there, then merge.".to_owned(),
            &[],
        ),
        MergeRefusal::ChildBusy { sessions } => (
            match sessions.len() {
                1 => "An agent still works in this worktree. Stop it, then merge.".to_owned(),
                n => format!("{n} agents still work in this worktree. Stop them, then merge."),
            },
            &[],
        ),
        MergeRefusal::ChildDirty { files } => (
            "This worktree has uncommitted changes. Commit or discard them, then merge.".to_owned(),
            files,
        ),
        MergeRefusal::NothingToMerge => (
            "Nothing to merge: this worktree has no commits the root lacks.".to_owned(),
            &[],
        ),
        MergeRefusal::Conflicts { files } => (
            "Merging would conflict, so nothing changed. These files differ on both sides."
                .to_owned(),
            files,
        ),
        MergeRefusal::RootDirty { files } => (
            "The root worktree has uncommitted changes. Commit or discard them, then merge."
                .to_owned(),
            files,
        ),
        MergeRefusal::NotLive => (
            "This worktree is already merged or discarded.".to_owned(),
            &[],
        ),
    };
    RefusalText {
        headline,
        files: files.iter().take(FILES_SHOWN).cloned().collect(),
        more: files.len().saturating_sub(FILES_SHOWN),
    }
}

/// The new chat's dialog: its title.
pub(crate) const NEW_CHAT_TITLE: &str = "New chat in a child worktree";

/// The new chat's dialog: its name field's note.
pub(crate) const NEW_CHAT_NOTE: &str =
    "The name of the worktree. Its branch is cut from the root's current commit.";

/// The new chat's dialog: its button.
pub(crate) const NEW_CHAT_OK: &str = "Cut and Chat";

/// What a cut says when the root's uncommitted files stayed behind: the
/// child starts from the root's last commit.
pub(crate) fn cut_without(files: u32) -> String {
    match files {
        1 => "Cut from the last commit. 1 uncommitted file stayed in the root.".to_owned(),
        n => format!("Cut from the last commit. {n} uncommitted files stayed in the root."),
    }
}

/// The merge picker's title.
pub(crate) const MERGE_TITLE: &str = "Merge a worktree";

/// The discard picker's title.
pub(crate) const DISCARD_PICK_TITLE: &str = "Discard a worktree";

/// The terminal picker's title.
pub(crate) const TERMINAL_PICK_TITLE: &str = "Open a terminal in a worktree";

/// The reveal picker's title.
pub(crate) const REVEAL_PICK_TITLE: &str = "Reveal a worktree's folder";

/// The pickers' note when the Workspace has no live child.
pub(crate) const NO_CHILDREN: &str = "This Workspace has no child worktrees.";

/// The Changes picker's tooltip.
pub(crate) const PICKER_TIP: &str = "Choose the worktree to show";

/// The Changes picker's entry and chip for the root worktree.
pub(crate) const PICKER_ROOT: &str = "Root";

/// What a failure of phase 21 says.
pub(crate) fn failure(failure: &Failure) -> String {
    match failure {
        Failure::MergeRefused { refusal: why } => refusal(why).headline,
        Failure::WorktreeCutRefused { message } => {
            format!("Couldn't cut the worktree: {message}")
        }
        Failure::WorktreeNotFound => "That worktree is gone.".to_owned(),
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
