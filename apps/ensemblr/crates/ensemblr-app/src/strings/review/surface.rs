//! The code surface's words: its toolbar, its notices, a gap's buttons,
//! a thread's actions, the composer, the conflict view, the Markdown
//! preview.

use ensemblr_client::ConflictKind;

/// The toolbar's toggles.
pub(crate) const UNIFIED: &str = "Unified";
/// Side by side.
pub(crate) const SPLIT: &str = "Split";
/// Why split is off.
pub(crate) const SPLIT_NARROW: &str =
    "Split needs 900 px of width. Widen the window or close a panel.";
/// The wrap toggle's tooltip: long lines wrap.
pub(crate) const WRAP: &str = "Wrap long lines";
/// The hidden characters toggle's tooltip.
pub(crate) const HIDDEN: &str = "Show hidden characters";
/// The whole file toggle's tooltip: the whole file around the changes.
pub(crate) const WHOLE: &str = "Show the whole file";
/// The file is viewed.
pub(crate) const VIEWED: &str = "Viewed";
/// The menu that holds wrap, hidden characters and whole file on a narrow
/// surface.
pub(crate) const VIEW: &str = "View";
/// Its items, in Title Case as menu items are.
pub(crate) const MENU_WRAP: &str = "Wrap Lines";
/// Hidden characters, in the View menu.
pub(crate) const MENU_HIDDEN: &str = "Show Hidden Characters";
/// The whole file, in the View menu.
pub(crate) const MENU_WHOLE: &str = "Show Whole File";
/// A Markdown file's source.
pub(crate) const SOURCE: &str = "Source";
/// A Markdown file's preview.
pub(crate) const PREVIEW: &str = "Preview";

/// A file outside the worktree: read-only.
pub(crate) const OUTSIDE: &str = "Outside Workspace";

/// A side over the display limit.
pub(crate) fn truncated(lines: u32) -> String {
    format!(
        "Showing the first 20,000 of {} lines; the rest is too big to show here.",
        thousands(lines)
    )
}

/// A binary file.
pub(crate) fn binary(old: Option<String>, new: Option<String>) -> String {
    match (old, new) {
        (Some(old), Some(new)) => format!("Binary file: {old} before, {new} after."),
        (None, Some(new)) => format!("Binary file, {new}."),
        (Some(old), None) => format!("Binary file, {old}, deleted."),
        (None, None) => "Binary file.".to_owned(),
    }
}

/// `count` with thousands separated: `12,000`.
pub(crate) fn thousands(count: u32) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// A gap's buttons.
pub(crate) const GAP_UP: &str = "\u{2191} 20";
/// From its bottom.
pub(crate) const GAP_DOWN: &str = "\u{2193} 20";

/// All of a gap.
pub(crate) fn gap_all(lines: u32) -> String {
    if lines == 1 {
        "Show 1 hidden line".to_owned()
    } else {
        format!("Show {} hidden lines", thousands(lines))
    }
}

/// The document is on its way.
pub(crate) const LOADING: &str = "Opening…";
/// Nothing changed in it.
pub(crate) const NO_DIFF: &str = "No changes in this file.";
/// An empty file.
pub(crate) const EMPTY_FILE: &str = "This file is empty.";

/// The composer.
pub(crate) const COMPOSER_PLACEHOLDER: &str = "Leave a comment";
/// Its send button.
pub(crate) const POST: &str = "Comment";
/// Its cancel button.
pub(crate) const CANCEL: &str = "Cancel";
/// While it sends.
pub(crate) const POSTING: &str = "Posting…";
/// A comment on the whole file.
pub(crate) const ON_FILE: &str = "On this file";

/// A thread's actions.
pub(crate) const RESOLVE: &str = "Resolve";
/// Open it again.
pub(crate) const REOPEN: &str = "Reopen";
/// Answer it.
pub(crate) const REPLY: &str = "Reply";
/// The reply field, empty.
pub(crate) const REPLY_PLACEHOLDER: &str = "Write a reply…";
/// The reply dialog's title, naming whom it answers: `author` as a
/// thread names them, "You" for the user's own comment.
pub(crate) fn reply_to(author: &str) -> String {
    if author == "You" {
        "Reply to your comment".to_owned()
    } else {
        format!("Reply to {author}")
    }
}
/// To the chat.
pub(crate) const TO_CHAT: &str = "Add to chat";
/// The file's diff, from a thread.
pub(crate) const OPEN_DIFF: &str = "Open diff";
/// Gone.
pub(crate) const DELETE: &str = "Delete";
/// On GitHub.
pub(crate) const ON_GITHUB: &str = "Open on GitHub";
/// A resolved thread, collapsed.
pub(crate) fn resolved(by: &str) -> String {
    format!("Resolved by {by}")
}

/// The row menu's copy items.
pub(crate) const COPY_LINE: &str = "Copy Line";
/// The whole hunk.
pub(crate) const COPY_HUNK: &str = "Copy Hunk";
/// A comment on the line.
pub(crate) const COMMENT_HERE: &str = "Comment on Line";

/// The conflict view's line, side by side when `split`, else one above the
/// other.
pub(crate) const fn conflict(kind: ConflictKind, split: bool) -> &'static str {
    match (kind, split) {
        (ConflictKind::InProgress, true) => "Unmerged: ours on the left, theirs on the right.",
        (ConflictKind::InProgress, false) => "Unmerged: ours first, then theirs.",
        (ConflictKind::AgainstBase, true) => {
            "Would conflict with the base: this branch on the left, the base on the right."
        }
        (ConflictKind::AgainstBase, false) => {
            "Would conflict with the base: this branch first, then the base."
        }
    }
}
/// Its one action.
pub(crate) const ASK_AGENT: &str = "Ask the agent to resolve";

/// A dialog that couldn't load: closes it.
pub(crate) const CLOSE: &str = "Close";
/// A dialog that couldn't load: asks again.
pub(crate) const TRY_AGAIN: &str = "Try again";

#[cfg(test)]
mod tests {
    use ensemblr_client::ConflictKind;

    use super::{binary, conflict, reply_to, thousands};

    #[test]
    fn a_reply_names_whom_it_answers() {
        assert_eq!(reply_to("@mkovacs"), "Reply to @mkovacs");
        assert_eq!(reply_to("You"), "Reply to your comment");
    }

    #[test]
    fn a_conflict_says_where_each_side_shows() {
        assert!(conflict(ConflictKind::InProgress, true).contains("on the left"));
        assert!(conflict(ConflictKind::InProgress, false).contains("first, then"));
        assert!(conflict(ConflictKind::AgainstBase, false).contains("then the base"));
    }

    #[test]
    fn big_counts_read_with_separators() {
        assert_eq!(thousands(12_000), "12,000");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn a_binary_file_names_its_sizes() {
        assert_eq!(
            binary(Some("12.0 KB".to_owned()), Some("14.2 KB".to_owned())),
            "Binary file: 12.0 KB before, 14.2 KB after."
        );
    }
}
