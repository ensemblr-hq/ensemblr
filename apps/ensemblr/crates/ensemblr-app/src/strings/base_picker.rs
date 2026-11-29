//! The Base branch's words: the title band's chip that names it and the
//! picker it opens.

use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// The chip beside the branch: the Workspace merges into `base`.
pub(crate) fn into(base: Option<&str>) -> String {
    match base {
        Some(base) => tr_with("base-picker-into", &[("base", base.into())]),
        None => tr("base-picker-none").to_owned(),
    }
}

/// The chip's tooltip: what the Base branch decides, and that picking one
/// leaves the worktree alone.
pub(crate) const TIP: Msg = msg("base-picker-tip");

/// What the search field searches.
pub(crate) const SEARCH: Msg = msg("base-picker-search");

/// The list while the daemon is asked.
pub(crate) const LOADING: Msg = msg("base-picker-loading");

/// A branch only the remote has.
pub(crate) const REMOTE: Msg = msg("base-picker-remote");

/// The list with nothing in it, with `typed` or not.
pub(crate) fn nothing(typed: bool) -> &'static str {
    if typed {
        tr("base-picker-nothing-typed")
    } else {
        tr("base-picker-nothing")
    }
}

#[cfg(test)]
mod tests {
    use super::into;

    #[test]
    fn the_chip_names_the_base_or_says_there_is_none() {
        assert_eq!(into(Some("main")), "into main");
        assert_eq!(into(None), "No base branch");
    }
}
