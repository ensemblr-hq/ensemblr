//! The Base branch's words: the title band's chip that names it and the
//! picker it opens.

/// The chip beside the branch: the Workspace merges into `base`.
pub(crate) fn into(base: Option<&str>) -> String {
    match base {
        Some(base) => format!("into {base}"),
        None => "No base branch".to_owned(),
    }
}

/// The chip's tooltip: what the Base branch decides, and that picking one
/// leaves the worktree alone.
pub(crate) const TIP: &str = "Base branch: what the diff compares against and a new pull request opens into. \
     Changing it leaves the worktree as it is.";

/// What the search field searches.
pub(crate) const SEARCH: &str = "Search branches to merge into";

/// The list while the daemon is asked.
pub(crate) const LOADING: &str = "Loading…";

/// A branch only the remote has.
pub(crate) const REMOTE: &str = "Remote";

/// The list with nothing in it, with `typed` or not.
pub(crate) const fn nothing(typed: bool) -> &'static str {
    if typed {
        "No branches match your search."
    } else {
        "No other branches."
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
