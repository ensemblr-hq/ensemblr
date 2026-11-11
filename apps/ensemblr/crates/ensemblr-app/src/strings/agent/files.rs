//! Builder C's words (phase 11): the attach-and-link button and its menu,
//! the linked row, the offer to link a folder outside the Workspace, the
//! prompt's Restore item, the checkpoint picker, and the restore dialog.

use crate::model::agent::files::{Blocked, Undo};

/// The attach-and-link button's tooltip.
pub(crate) const MENU: &str = "Attach a folder or a summary, or link a directory";
/// The attach-and-link button's label while no directory is linked.
pub(crate) const ADD: &str = "Add Folder";
/// The menu's heading over the directories linked lately.
pub(crate) const RECENT: &str = "Recent";
/// The menu's heading over the Workspace's saved Session summaries,
/// shown only when there is one to attach.
pub(crate) const SUMMARIES: &str = "Summaries";
/// A summary's row: its title and when it was saved.
pub(crate) fn summary_row(title: &str, ago: &str) -> String {
    format!("{title} · {ago}")
}
/// The menu's Recent heading with nothing under it.
pub(crate) const NO_RECENT: &str = "No directories linked yet";
/// The folder picker's accept button for Attach Folder….
pub(crate) const PICK_ATTACH: &str = "Attach";
/// The folder picker's accept button for Link Directory….
pub(crate) const PICK_LINK: &str = "Link";

/// The linked row's label.
pub(crate) const LINKED: &str = "Linked";
/// The linked row's tooltip: what a link lets the agent do, and what it
/// doesn't hold back (ADR 0109).
pub(crate) const LINKED_TOOLTIP: &str = "The agent can read these folders. Its file tools can't \
                                          write to them; a shell command still can unless your \
                                          permission mode asks first.";
/// The linked row while a turn runs and the change waits.
pub(crate) const PENDING: &str = "Applies on the next send";
/// A linked directory's remove button.
pub(crate) const UNLINK: &str = "Unlink";
/// The offer's button.
pub(crate) const LINK_IT: &str = "Link directory";
/// The offer's dismiss button.
pub(crate) const DISMISS: &str = "Dismiss";

/// The offer beside a folder the Workspace doesn't hold.
pub(crate) fn outside(path: &str) -> String {
    format!("{path} is outside this Workspace.")
}

/// A prompt's menu item.
pub(crate) const RESTORE_ITEM: &str = "Restore Files to Before This Turn…";

/// Why a prompt's Restore item is off.
pub(crate) const fn blocked(blocked: Blocked) -> &'static str {
    match blocked {
        Blocked::TurnsRunning => "Wait for this Workspace's agents to finish.",
        Blocked::Disconnected => "Ensemblr isn't connected to its daemon.",
        Blocked::Pruned => "This checkpoint is gone: only the newest 200 are kept.",
    }
}

/// The restore dialog's title once the restore failed.
pub(crate) const RESTORE_FAILED: &str = "Couldn't restore files";

/// The picker's title.
pub(crate) const PICKER_TITLE: &str = "Restore a checkpoint";
/// The picker's line under its title.
pub(crate) const PICKER_NOTE: &str = "Each turn saves the Workspace's files as it starts. Pick \
                                       the turn to go back to before.";
/// The picker with nothing to list.
pub(crate) const PICKER_EMPTY: &str = "No checkpoints yet. One is saved as each turn starts.";
/// A backup's line in the picker: the files as they were before a
/// restore.
pub(crate) const BACKUP: &str = "Your files before a restore";
/// A checkpoint whose chat is gone.
pub(crate) const NO_CHAT: &str = "A closed chat";

/// The picker's second line: the chat (none for a backup), how long ago,
/// and how many files a restore would change.
pub(crate) fn picker_meta(chat: Option<&str>, age_ms: i64, files: Option<u32>) -> String {
    let parts: Vec<String> = chat
        .map(str::to_owned)
        .into_iter()
        .chain(std::iter::once(ago(age_ms)))
        .chain(files.map(count_files))
        .collect();
    parts.join(" · ")
}

/// How long ago, in the picker's words.
pub(crate) fn ago(age_ms: i64) -> String {
    let minutes = age_ms.max(0) / 60_000;
    match minutes {
        0 => "just now".to_owned(),
        1..=59 => format!("{minutes} min ago"),
        60..=1_439 => format!("{} h ago", minutes / 60),
        _ => match minutes / 1_440 {
            1 => "yesterday".to_owned(),
            days => format!("{days} days ago"),
        },
    }
}

/// `files` files.
pub(crate) fn count_files(files: u32) -> String {
    if files == 1 {
        "1 file".to_owned()
    } else {
        format!("{files} files")
    }
}

/// The restore dialog's title.
pub(crate) fn restore_title(prompt: Option<&str>) -> String {
    match prompt {
        Some(prompt) => format!("Restore files to before \u{2018}{prompt}\u{2019}?"),
        None => "Restore files to before this turn?".to_owned(),
    }
}

/// The dialog's heading over the files.
pub(crate) fn files_change(files: usize) -> String {
    match files {
        0 => "No file changes: the files are as they were.".to_owned(),
        1 => "1 file changes".to_owned(),
        files => format!("{files} files change"),
    }
}

/// The dialog's promise.
pub(crate) const BACKUP_NOTE: &str =
    "Your current files are saved as a checkpoint first, so you can undo this.";

/// The commits since the checkpoint, which stay.
pub(crate) fn commits_since(commits: u32) -> String {
    if commits == 1 {
        "1 commit made since stays; its changes will show as unstaged.".to_owned()
    } else {
        format!("{commits} commits made since stay; their changes will show as unstaged.")
    }
}

/// What a restore does to one file.
pub(crate) const fn undo(undo: Undo) -> &'static str {
    match undo {
        Undo::Remove => "removed",
        Undo::Revert => "reverted",
        Undo::BringBack => "brought back",
    }
}

/// The checkbox under the files.
pub(crate) const BRANCH: &str = "Also branch the conversation here";
/// Asks the daemon again after a load failed.
pub(crate) const RETRY: &str = "Retry";
/// The dialog's Cancel.
pub(crate) const CANCEL: &str = "Cancel";
/// The dialog's confirm.
pub(crate) const RESTORE: &str = "Restore files";
/// The confirm while the restore runs.
pub(crate) const RESTORING: &str = "Restoring…";
/// The toast once it's done.
pub(crate) fn restored(files: u32) -> String {
    format!(
        "Restored {}. The files from before are in a checkpoint.",
        count_files(files)
    )
}

#[cfg(test)]
mod tests {
    use super::{ago, commits_since, files_change, picker_meta, restore_title};

    #[test]
    fn ages_read_in_whole_units() {
        assert_eq!(ago(-5), "just now");
        assert_eq!(ago(59_999), "just now");
        assert_eq!(ago(4 * 60_000), "4 min ago");
        assert_eq!(ago(3 * 3_600_000), "3 h ago");
        assert_eq!(ago(30 * 3_600_000), "yesterday");
        assert_eq!(ago(5 * 86_400_000), "5 days ago");
    }

    #[test]
    fn counts_agree_with_their_nouns() {
        assert_eq!(
            picker_meta(Some("Fix it"), 0, Some(1)),
            "Fix it · just now · 1 file"
        );
        assert_eq!(picker_meta(Some("Fix it"), 0, None), "Fix it · just now");
        assert_eq!(picker_meta(None, 60_000, Some(0)), "1 min ago · 0 files");
        assert_eq!(files_change(2), "2 files change");
        assert!(commits_since(1).starts_with("1 commit made since stays"));
        assert!(commits_since(3).starts_with("3 commits made since stay;"));
        assert_eq!(
            restore_title(Some("Fix the dock")),
            "Restore files to before \u{2018}Fix the dock\u{2019}?"
        );
    }
}
