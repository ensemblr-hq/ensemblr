//! The code surface's words: its toolbar, its notices, a gap's buttons,
//! a thread's actions, the composer, the conflict view, the Markdown
//! preview.

use ensemblr_client::ConflictKind;
use ensemblr_lang::Msg;

use crate::strings::chat::composer::thousands;
use crate::strings::{msg, tr, tr_with};

/// The toolbar's toggles.
pub(crate) const UNIFIED: Msg = msg("review-surface-unified");
/// Side by side.
pub(crate) const SPLIT: Msg = msg("review-surface-split");
/// Why split is off.
pub(crate) const SPLIT_NARROW: Msg = msg("review-surface-split-narrow");
/// The wrap toggle's tooltip: long lines wrap.
pub(crate) const WRAP: Msg = msg("review-surface-wrap");
/// The hidden characters toggle's tooltip.
pub(crate) const HIDDEN: Msg = msg("review-surface-hidden");
/// The whole file toggle's tooltip: the whole file around the changes.
pub(crate) const WHOLE: Msg = msg("review-surface-whole");
/// The file is viewed.
pub(crate) const VIEWED: Msg = msg("review-surface-viewed");
/// The menu that holds wrap, hidden characters and whole file on a narrow
/// surface.
pub(crate) const VIEW: Msg = msg("review-surface-view");
/// Its items, in Title Case as menu items are.
pub(crate) const MENU_WRAP: Msg = msg("review-surface-menu-wrap");
/// Hidden characters, in the View menu.
pub(crate) const MENU_HIDDEN: Msg = msg("review-surface-menu-hidden");
/// The whole file, in the View menu.
pub(crate) const MENU_WHOLE: Msg = msg("review-surface-menu-whole");
/// A Markdown file's source.
pub(crate) const SOURCE: Msg = msg("review-surface-source");
/// A Markdown file's preview.
pub(crate) const PREVIEW: Msg = msg("review-surface-preview");

/// A file outside the worktree: read-only.
pub(crate) const OUTSIDE: Msg = msg("review-surface-outside");

/// A side over the display limit.
pub(crate) fn truncated(lines: u32) -> String {
    tr_with(
        "review-surface-truncated",
        &[("lines", thousands(u64::from(lines)).into())],
    )
}

/// A binary file.
pub(crate) fn binary(old: Option<String>, new: Option<String>) -> String {
    match (old, new) {
        (Some(old), Some(new)) => tr_with(
            "review-surface-binary-changed",
            &[("old", old.into()), ("new", new.into())],
        ),
        (None, Some(new)) => tr_with("review-surface-binary-added", &[("size", new.into())]),
        (Some(old), None) => tr_with("review-surface-binary-deleted", &[("size", old.into())]),
        (None, None) => tr("review-surface-binary").to_owned(),
    }
}

/// A gap's buttons.
pub(crate) const GAP_UP: Msg = msg("review-surface-gap-up");
/// From its bottom.
pub(crate) const GAP_DOWN: Msg = msg("review-surface-gap-down");

/// All of a gap.
pub(crate) fn gap_all(lines: u32) -> String {
    if lines == 1 {
        tr("review-surface-gap-all-one").to_owned()
    } else {
        tr_with(
            "review-surface-gap-all",
            &[("lines", thousands(u64::from(lines)).into())],
        )
    }
}

/// The document is on its way.
pub(crate) const LOADING: Msg = msg("review-surface-loading");
/// Nothing changed in it.
pub(crate) const NO_DIFF: Msg = msg("review-surface-no-diff");
/// An empty file.
pub(crate) const EMPTY_FILE: Msg = msg("review-surface-empty-file");

/// The composer.
pub(crate) const COMPOSER_PLACEHOLDER: Msg = msg("review-surface-composer-placeholder");
/// Its send button.
pub(crate) const POST: Msg = msg("review-surface-post");
/// Its cancel button.
pub(crate) const CANCEL: Msg = msg("review-surface-cancel");
/// While it sends.
pub(crate) const POSTING: Msg = msg("review-surface-posting");
/// A comment on the whole file.
pub(crate) const ON_FILE: Msg = msg("review-surface-on-file");

/// A thread's actions.
pub(crate) const RESOLVE: Msg = msg("review-surface-resolve");
/// Open it again.
pub(crate) const REOPEN: Msg = msg("review-surface-reopen");
/// Answer it.
pub(crate) const REPLY: Msg = msg("review-surface-reply");
/// The reply field, empty.
pub(crate) const REPLY_PLACEHOLDER: Msg = msg("review-surface-reply-placeholder");
/// The reply dialog's title, naming whom it answers: `author` as a
/// thread names them, "You" for the user's own comment.
pub(crate) fn reply_to(author: &str) -> String {
    if author == tr("review-checks-author-you") {
        tr("review-surface-reply-to-you").to_owned()
    } else {
        tr_with("review-surface-reply-to", &[("author", author.into())])
    }
}
/// To the chat.
pub(crate) const TO_CHAT: Msg = msg("review-surface-to-chat");
/// The file's diff, from a thread.
pub(crate) const OPEN_DIFF: Msg = msg("review-surface-open-diff");
/// Gone.
pub(crate) const DELETE: Msg = msg("review-surface-delete");
/// Open a thread on its forge.
pub(crate) fn on_forge(forge: Option<ensemblr_core::forge::Forge>) -> String {
    tr_with(
        "review-surface-on-forge",
        &[crate::strings::forge::forge_arg(forge)],
    )
}
/// A resolved thread, collapsed.
pub(crate) fn resolved(by: &str) -> String {
    tr_with("review-surface-resolved-by", &[("by", by.into())])
}

/// The row menu's copy items.
pub(crate) const COPY_LINE: Msg = msg("review-surface-copy-line");
/// The whole hunk.
pub(crate) const COPY_HUNK: Msg = msg("review-surface-copy-hunk");
/// A comment on the line.
pub(crate) const COMMENT_HERE: Msg = msg("review-surface-comment-here");

/// The conflict view's line, side by side when `split`, else one above the
/// other.
pub(crate) fn conflict(kind: ConflictKind, split: bool) -> &'static str {
    match (kind, split) {
        (ConflictKind::InProgress, true) => tr("review-surface-conflict-in-progress-split"),
        (ConflictKind::InProgress, false) => tr("review-surface-conflict-in-progress"),
        (ConflictKind::AgainstBase, true) => tr("review-surface-conflict-against-base-split"),
        (ConflictKind::AgainstBase, false) => tr("review-surface-conflict-against-base"),
    }
}
/// Its one action.
pub(crate) const ASK_AGENT: Msg = msg("review-surface-ask-agent");

/// A dialog that couldn't load: closes it.
pub(crate) const CLOSE: Msg = msg("review-surface-close");
/// A dialog that couldn't load: asks again.
pub(crate) const TRY_AGAIN: Msg = msg("review-surface-try-again");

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
