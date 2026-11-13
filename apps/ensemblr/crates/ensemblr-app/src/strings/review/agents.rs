//! The Agents tab's words: its empty line, what a closed row says and what a
//! click on it does, and the context reading on a row's second line.

/// The tab with no Session in its Workspace.
pub(crate) const EMPTY: &str = "No agents in this Workspace yet.";

/// The tab whose every Session is closed, while closed ones are hidden.
pub(crate) const ALL_CLOSED_HIDDEN: &str = "No open agents. Closed ones are hidden.";

/// A closed row's last line.
pub(crate) const CLOSED: &str = "Closed";

/// A closed row's tooltip: what a click does.
pub(crate) const REOPEN: &str = "Closed. Click to reopen it in a tab.";

/// A row's context reading, in whole percent.
pub(crate) fn context(percent: u8) -> String {
    format!("Context {percent}%")
}

#[cfg(test)]
mod tests {
    use super::context;

    #[test]
    fn a_context_reading_names_what_it_measures() {
        assert_eq!(context(37), "Context 37%");
    }
}
