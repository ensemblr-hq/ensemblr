//! What the Task view says about a Task shared with other Accounts: who
//! may invite, who sent a message, who is typing, and how often this
//! Machine tells the daemon that its user is (ADR 0066).

use concierge_client::Sharing;
use ensemblr_lang::Msg;

use crate::words::{msg, tr, tr_with};

/// Why Invite is off for a Task in a Project.
pub(crate) const IN_A_PROJECT: Msg = msg("sharing-in-a-project");

/// What the Collaborators panel says to a Collaborator the starter removed.
pub(crate) fn removed_line(owner: &str) -> String {
    tr_with("sharing-removed-line", &[("owner", owner.into())])
}

/// What the Collaborators panel says to a Collaborator.
pub(crate) fn started_by_line(owner: &str) -> String {
    tr_with("sharing-started-by", &[("owner", owner.into())])
}

/// The label above the user's message in a shared Task: "You" for this
/// Account's own, the sender's address for another Account's. A Task
/// nobody shares has none.
pub(crate) fn sender_label(shared: bool, sender: Option<&str>) -> Option<String> {
    shared.then(|| {
        sender
            .unwrap_or_else(|| tr("sharing-sender-you"))
            .to_owned()
    })
}

/// The line above the composer while people in other Accounts type: `None`
/// when nobody does.
pub(crate) fn typing_line(typing: &[String]) -> Option<String> {
    match typing {
        [] => None,
        [one] => Some(tr_with("sharing-typing-one", &[("name", one.into())])),
        [first, second] => Some(tr_with(
            "sharing-typing-two",
            &[("first", first.into()), ("second", second.into())],
        )),
        [first, others @ ..] => Some(tr_with(
            "sharing-typing-many",
            &[("first", first.into()), ("count", others.len().into())],
        )),
    }
}

/// Whether this Machine's user may write to the Task: not once the starter
/// removed their Account from it.
pub(crate) const fn can_write(sharing: &Sharing) -> bool {
    !sharing.removed
}

/// Whether this Machine tells the daemon about typing: in a shared Task its
/// user can still write to.
pub(crate) fn tells_typing(sharing: &Sharing) -> bool {
    sharing.is_shared() && can_write(sharing)
}

/// How long the daemon is told "typing" at most once, in milliseconds.
pub(crate) const TYPING_EVERY_MS: u64 = 3_000;

/// Decides when the daemon is told the user is typing: at most once every
/// [`TYPING_EVERY_MS`] while they type, and told they stopped only after it
/// was told they typed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TypingThrottle {
    /// When the daemon was last told "typing", while it still thinks so.
    told: Option<u64>,
}

impl TypingThrottle {
    /// The text changed at `now` (milliseconds since the Unix epoch), and
    /// `empty` says whether anything is left in it. Returns what to tell the
    /// daemon, if anything.
    pub(crate) const fn text_changed(&mut self, now: u64, empty: bool) -> Option<bool> {
        if empty {
            return self.stopped();
        }
        match self.told {
            Some(at) if now.saturating_sub(at) < TYPING_EVERY_MS => None,
            _ => {
                self.told = Some(now);
                Some(true)
            }
        }
    }

    /// The user stopped: the message went out or the text is gone. Returns
    /// `Some(false)` only when the daemon was told they typed.
    pub(crate) const fn stopped(&mut self) -> Option<bool> {
        match self.told.take() {
            Some(_) => Some(false),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn typing_names_one_two_or_a_crowd() {
        assert_eq!(typing_line(&[]), None);
        assert_eq!(
            typing_line(&names(&["ana@example.com"])).as_deref(),
            Some("ana@example.com is typing…")
        );
        assert_eq!(
            typing_line(&names(&["ana@example.com", "bo@example.com"])).as_deref(),
            Some("ana@example.com and bo@example.com are typing…")
        );
        assert_eq!(
            typing_line(&names(&["a@x.com", "b@x.com", "c@x.com"])).as_deref(),
            Some("a@x.com and 2 others are typing…")
        );
    }

    #[test]
    fn only_a_shared_task_labels_its_senders() {
        assert_eq!(sender_label(false, None), None);
        assert_eq!(sender_label(false, Some("ana@example.com")), None);
        assert_eq!(sender_label(true, None).as_deref(), Some("You"));
        assert_eq!(
            sender_label(true, Some("ana@example.com")).as_deref(),
            Some("ana@example.com")
        );
    }

    #[test]
    fn typing_is_told_at_most_every_three_seconds() {
        let mut throttle = TypingThrottle::default();
        assert_eq!(throttle.text_changed(1_000, false), Some(true));
        assert_eq!(throttle.text_changed(1_500, false), None);
        assert_eq!(throttle.text_changed(3_999, false), None);
        assert_eq!(throttle.text_changed(4_000, false), Some(true));
        assert_eq!(throttle.text_changed(4_001, false), None);
    }

    #[test]
    fn not_typing_is_told_only_after_typing_was() {
        let mut throttle = TypingThrottle::default();
        // Nothing was told, so there is nothing to take back.
        assert_eq!(throttle.text_changed(0, true), None);
        assert_eq!(throttle.stopped(), None);

        assert_eq!(throttle.text_changed(10, false), Some(true));
        assert_eq!(throttle.text_changed(20, true), Some(false));
        assert_eq!(throttle.stopped(), None);

        // Typing again right after starts over, without the wait.
        assert_eq!(throttle.text_changed(30, false), Some(true));
        assert_eq!(throttle.stopped(), Some(false));
        assert_eq!(throttle.text_changed(40, false), Some(true));
    }

    #[test]
    fn a_removed_collaborator_tells_nobody_and_cant_write() {
        let mut sharing = Sharing::default();
        assert!(!tells_typing(&sharing));
        sharing.owner = Some("ana@example.com".to_owned());
        assert!(tells_typing(&sharing));
        sharing.removed = true;
        assert!(!tells_typing(&sharing));
        assert!(!can_write(&sharing));
    }
}
