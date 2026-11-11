//! Which saved Session summaries a chat offers to attach: the
//! Workspace's, as the daemon lists them from `.context/summaries/`,
//! without the chat's own Session's or one it already attached, newest
//! first. The attach menu lists them; an empty chat suggests the first
//! few above its composer.

use std::path::PathBuf;

use ensemblr_client::SavedSummary;
use ensemblr_core::SessionId;

/// The most summaries an empty chat suggests.
pub(crate) const SUGGEST_MAX: usize = 3;

/// The most summaries the attach menu lists.
pub(crate) const MENU_MAX: usize = 8;

/// The longest title a suggestion shows, in characters.
const SHORT_MAX: usize = 40;

/// `title` as a suggestion shows it: cut to [`SHORT_MAX`] characters
/// with an ellipsis.
pub(crate) fn short_title(title: &str) -> String {
    if title.chars().count() <= SHORT_MAX {
        return title.to_owned();
    }
    let cut: String = title.chars().take(SHORT_MAX - 1).collect();
    format!("{}…", cut.trim_end())
}

/// The summaries of `saved` a chat whose Session is `own` (`None` for a
/// draft tab) may attach: not its own, not one in `attached`, newest
/// first.
pub(crate) fn choices<'a>(
    saved: &'a [SavedSummary],
    own: Option<SessionId>,
    attached: &[PathBuf],
) -> Vec<&'a SavedSummary> {
    let mut kept: Vec<&SavedSummary> = saved
        .iter()
        .filter(|summary| own.is_none() || summary.session != own)
        .filter(|summary| !attached.contains(&summary.path))
        .collect();
    kept.sort_by_key(|summary| std::cmp::Reverse(summary.captured_at));
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(n: u8) -> SessionId {
        format!("00000000-0000-0000-0000-0000000000{n:02x}")
            .parse()
            .unwrap()
    }

    fn saved(n: u8, captured_at: i64) -> SavedSummary {
        SavedSummary {
            session: Some(session(n)),
            title: format!("Chat {n}"),
            captured_at,
            path: PathBuf::from(format!(".context/summaries/{n}.md")),
        }
    }

    fn titles(choices: &[&SavedSummary]) -> Vec<String> {
        choices
            .iter()
            .map(|summary| summary.title.clone())
            .collect()
    }

    #[test]
    fn a_chat_is_offered_every_other_summary_newest_first() {
        let all = [saved(1, 100), saved(2, 300), saved(3, 200)];
        assert_eq!(
            titles(&choices(&all, Some(session(3)), &[])),
            ["Chat 2", "Chat 1"]
        );
    }

    #[test]
    fn a_draft_tab_is_offered_them_all() {
        let mut hand_written = saved(4, 50);
        hand_written.session = None;
        let all = [saved(1, 100), hand_written];
        assert_eq!(titles(&choices(&all, None, &[])), ["Chat 1", "Chat 4"]);
    }

    #[test]
    fn a_long_title_is_cut_with_an_ellipsis() {
        assert_eq!(short_title("Fixed the parser"), "Fixed the parser");
        let long = "a".repeat(60);
        let short = short_title(&long);
        assert_eq!(short.chars().count(), SHORT_MAX);
        assert!(short.ends_with('…'));
    }

    #[test]
    fn a_summary_already_attached_is_not_offered_again() {
        let all = [saved(1, 100), saved(2, 300)];
        let attached = [PathBuf::from(".context/summaries/2.md")];
        assert_eq!(titles(&choices(&all, None, &attached)), ["Chat 1"]);
    }
}
