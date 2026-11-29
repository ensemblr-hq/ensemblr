//! Builder C's words (phase 11): the attach-and-link button and its menu,
//! the linked row, the offer to link a folder outside the Workspace, the
//! prompt's Restore item, the checkpoint picker, and the restore dialog.

use crate::model::agent::files::{Blocked, Undo};
use crate::strings::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// The attach-and-link button's tooltip.
pub(crate) const MENU: Msg = msg("agent-files-menu");
/// The attach-and-link button's label while no directory is linked.
pub(crate) const ADD: Msg = msg("agent-files-add");
/// The menu's heading over the directories linked lately.
pub(crate) const RECENT: Msg = msg("agent-files-recent");
/// The menu's heading over the Workspace's saved Session summaries,
/// shown only when there is one to attach.
pub(crate) const SUMMARIES: Msg = msg("agent-files-summaries");
/// A summary's row: its title and when it was saved.
pub(crate) fn summary_row(title: &str, ago: &str) -> String {
    tr_with(
        "agent-files-summary-row",
        &[("title", title.into()), ("ago", ago.into())],
    )
}
/// The menu's Recent heading with nothing under it.
pub(crate) const NO_RECENT: Msg = msg("agent-files-no-recent");
/// The folder picker's accept button for Attach Folder….
pub(crate) const PICK_ATTACH: Msg = msg("agent-files-pick-attach");
/// The folder picker's accept button for Link Directory….
pub(crate) const PICK_LINK: Msg = msg("agent-files-pick-link");

/// The linked row's label.
pub(crate) const LINKED: Msg = msg("agent-files-linked");
/// The linked row's tooltip: what a link lets the agent do, and what it
/// doesn't hold back (ADR 0109).
pub(crate) const LINKED_TOOLTIP: Msg = msg("agent-files-linked-tooltip");
/// The linked row while a turn runs and the change waits.
pub(crate) const PENDING: Msg = msg("agent-files-pending");
/// A linked directory's remove button.
pub(crate) const UNLINK: Msg = msg("agent-files-unlink");
/// The offer's button.
pub(crate) const LINK_IT: Msg = msg("agent-files-link-it");
/// The offer's dismiss button.
pub(crate) const DISMISS: Msg = msg("agent-files-dismiss");

/// The offer beside a folder the Workspace doesn't hold.
pub(crate) fn outside(path: &str) -> String {
    tr_with("agent-files-outside", &[("path", path.into())])
}

/// A prompt's menu item.
pub(crate) const RESTORE_ITEM: Msg = msg("agent-files-restore-item");

/// Why a prompt's Restore item is off.
pub(crate) fn blocked(blocked: Blocked) -> &'static str {
    match blocked {
        Blocked::TurnsRunning => tr("agent-files-blocked-turns-running"),
        Blocked::Disconnected => tr("agent-files-blocked-disconnected"),
        Blocked::Pruned => tr("agent-files-blocked-pruned"),
    }
}

/// The restore dialog's title once the restore failed.
pub(crate) const RESTORE_FAILED: Msg = msg("agent-files-restore-failed");

/// The picker's title.
pub(crate) const PICKER_TITLE: Msg = msg("agent-files-picker-title");
/// The picker's line under its title.
pub(crate) const PICKER_NOTE: Msg = msg("agent-files-picker-note");
/// The picker with nothing to list.
pub(crate) const PICKER_EMPTY: Msg = msg("agent-files-picker-empty");
/// A backup's line in the picker: the files as they were before a
/// restore.
pub(crate) const BACKUP: Msg = msg("agent-files-backup");
/// A checkpoint whose chat is gone.
pub(crate) const NO_CHAT: Msg = msg("agent-files-no-chat");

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
        0 => tr("agent-files-ago-just-now").to_owned(),
        1..=59 => tr_with("agent-files-ago-minutes", &[("minutes", minutes.into())]),
        60..=1_439 => tr_with("agent-files-ago-hours", &[("hours", (minutes / 60).into())]),
        _ => match minutes / 1_440 {
            1 => tr("agent-files-ago-yesterday").to_owned(),
            days => tr_with("agent-files-ago-days", &[("days", days.into())]),
        },
    }
}

/// `files` files.
pub(crate) fn count_files(files: u32) -> String {
    tr_with("agent-files-count-files", &[("files", files.into())])
}

/// The restore dialog's title.
pub(crate) fn restore_title(prompt: Option<&str>) -> String {
    match prompt {
        Some(prompt) => tr_with(
            "agent-files-restore-title-some",
            &[("prompt", prompt.into())],
        ),
        None => tr("agent-files-restore-title-none").to_owned(),
    }
}

/// The dialog's heading over the files.
pub(crate) fn files_change(files: usize) -> String {
    match files {
        0 => tr("agent-files-files-change-none").to_owned(),
        files => tr_with("agent-files-files-change", &[("files", files.into())]),
    }
}

/// The dialog's promise.
pub(crate) const BACKUP_NOTE: Msg = msg("agent-files-backup-note");

/// The commits since the checkpoint, which stay.
pub(crate) fn commits_since(commits: u32) -> String {
    tr_with("agent-files-commits-since", &[("commits", commits.into())])
}

/// What a restore does to one file.
pub(crate) fn undo(undo: Undo) -> &'static str {
    match undo {
        Undo::Remove => tr("agent-files-undo-remove"),
        Undo::Revert => tr("agent-files-undo-revert"),
        Undo::BringBack => tr("agent-files-undo-bring-back"),
    }
}

/// The checkbox under the files.
pub(crate) const BRANCH: Msg = msg("agent-files-branch");
/// Asks the daemon again after a load failed.
pub(crate) const RETRY: Msg = msg("agent-files-retry");
/// The dialog's Cancel.
pub(crate) const CANCEL: Msg = msg("agent-files-cancel");
/// The dialog's confirm.
pub(crate) const RESTORE: Msg = msg("agent-files-restore");
/// The confirm while the restore runs.
pub(crate) const RESTORING: Msg = msg("agent-files-restoring");
/// The toast once it's done.
pub(crate) fn restored(files: u32) -> String {
    tr_with("agent-files-restored", &[("files", files.into())])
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
