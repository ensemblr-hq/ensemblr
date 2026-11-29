//! The Agents tab's words: its empty line, what a closed row says and what a
//! click on it does, and the context reading on a row's second line.

use ensemblr_lang::Msg;

use crate::strings::{msg, tr_with};

/// The tab with no Session in its Workspace.
pub(crate) const EMPTY: Msg = msg("review-agents-empty");

/// The tab whose every Session is closed, while closed ones are hidden.
pub(crate) const ALL_CLOSED_HIDDEN: Msg = msg("review-agents-all-closed-hidden");

/// A closed row's last line.
pub(crate) const CLOSED: Msg = msg("review-agents-closed");

/// A closed row's tooltip: what a click does.
pub(crate) const REOPEN: Msg = msg("review-agents-reopen");

/// A row's context reading, in whole percent.
pub(crate) fn context(percent: u8) -> String {
    tr_with("review-agents-context", &[("percent", percent.into())])
}

#[cfg(test)]
mod tests {
    use super::context;

    #[test]
    fn a_context_reading_names_what_it_measures() {
        assert_eq!(context(37), "Context 37%");
    }
}
