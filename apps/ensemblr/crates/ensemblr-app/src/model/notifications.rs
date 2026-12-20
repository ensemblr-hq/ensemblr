//! The messages an agent sent the user when no Concierge could take them
//! (ADR 0252): the daemon keeps each one until it is opened, replays the
//! unread ones to every app that connects, and pushes the whole unread list
//! whenever it changes. This is the app's plain copy of the last list, in
//! the order the daemon sent it. Nothing here expires and nothing here
//! clears: a notification leaves only when the daemon's next list drops it.

use ensemblr_client::ConciergeNotification;
use std::collections::BTreeMap;

use ensemblr_core::{EnvironmentId, SessionId, WorkspaceId};

/// Which daemon a notification came from: `None` is this computer's, the
/// rest are other Ready Environments'.
pub(crate) type Source = Option<EnvironmentId>;

/// One notification's id: the daemon's own, and the daemon it is from, since
/// two daemons may hand out the same one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NotificationId {
    /// The daemon that holds it.
    pub(crate) source: Source,
    /// The id that daemon gave it.
    pub(crate) id: String,
}

/// One unread message from an agent to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notification {
    /// The daemon's id; opening it asks the daemon to clear this one.
    pub(crate) id: NotificationId,
    /// The sender's Workspace, which opening the notification shows.
    pub(crate) workspace: WorkspaceId,
    /// The sender's Session, whose tab opening it selects.
    pub(crate) session: Option<SessionId>,
    /// The message the agent wrote.
    pub(crate) text: String,
    /// Why the agent wrote it, as the control wire spells it; empty when it
    /// didn't say.
    pub(crate) reason: String,
}

impl Notification {
    /// The app's copy of `wire`, which `source`'s daemon sent.
    pub(crate) fn from_wire(source: Source, wire: ConciergeNotification) -> Self {
        Self {
            id: NotificationId {
                source,
                id: wire.id,
            },
            workspace: wire.workspace,
            session: wire.session,
            text: wire.message,
            reason: wire.reason,
        }
    }
}

/// What opening a notification shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    /// The sender's Workspace.
    pub(crate) workspace: WorkspaceId,
    /// The sender's Session.
    pub(crate) session: Option<SessionId>,
}

/// The unread notifications this app knows, from every daemon it follows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Notifications {
    by_source: BTreeMap<Source, Vec<Notification>>,
    unread: Vec<Notification>,
}

impl Notifications {
    /// Replaces what `source`'s daemon holds with its unread list.
    ///
    /// # Returns
    /// Whether anything changed.
    pub(crate) fn reset(&mut self, source: Source, all: Vec<Notification>) -> bool {
        let changed = if all.is_empty() {
            self.by_source.remove(&source).is_some()
        } else if self.by_source.get(&source) == Some(&all) {
            false
        } else {
            self.by_source.insert(source, all);
            true
        };
        if changed {
            self.unread = self.by_source.values().flatten().cloned().collect();
        }
        changed
    }

    /// The unread notifications, each daemon's in its own order, this
    /// computer's first.
    pub(crate) fn unread(&self) -> &[Notification] {
        &self.unread
    }

    /// How many are unread.
    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.unread.len()
    }

    /// What opening `id` shows, or `None` for one its daemon no longer lists.
    pub(crate) fn target(&self, id: &NotificationId) -> Option<Target> {
        self.unread.iter().find(|n| n.id == *id).map(|n| Target {
            workspace: n.workspace,
            session: n.session,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A notification numbered `n` from `source`, sent from the Workspace of
    /// the same number.
    fn note(source: Source, n: u128) -> Notification {
        Notification {
            id: NotificationId {
                source,
                id: format!("n{n}"),
            },
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(100 + n)),
            session: Some(SessionId::from_uuid(uuid::Uuid::from_u128(200 + n))),
            text: format!("message {n}"),
            reason: String::new(),
        }
    }

    /// Environment `n`.
    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn a_daemons_list_keeps_its_order() {
        let mut all = Notifications::default();
        assert!(all.reset(None, vec![note(None, 3), note(None, 1), note(None, 2)]));
        let order: Vec<_> = all.unread().iter().map(|n| n.id.id.as_str()).collect();
        assert_eq!(order, ["n3", "n1", "n2"]);
    }

    #[test]
    fn a_notification_stays_until_its_daemon_stops_listing_it() {
        let mut all = Notifications::default();
        all.reset(None, vec![note(None, 1), note(None, 2)]);
        assert!(!all.reset(None, vec![note(None, 1), note(None, 2)]));
        assert_eq!(all.count(), 2);
        assert!(all.reset(None, vec![note(None, 2)]));
        assert_eq!(all.count(), 1);
    }

    #[test]
    fn each_daemons_notifications_are_scoped_to_it() {
        let mut all = Notifications::default();
        all.reset(None, vec![note(None, 1)]);
        all.reset(Some(env(7)), vec![note(Some(env(7)), 1)]);
        assert_eq!(all.count(), 2);
        all.reset(None, Vec::new());
        assert_eq!(all.unread()[0].id.source, Some(env(7)));
        assert!(all.reset(Some(env(7)), Vec::new()));
        assert_eq!(all.count(), 0);
    }

    #[test]
    fn a_target_names_the_sender() {
        let mut all = Notifications::default();
        let first = note(None, 1);
        all.reset(None, vec![first.clone()]);
        let target = all.target(&first.id).expect("unread");
        assert_eq!(target.workspace, first.workspace);
        assert_eq!(target.session, first.session);
        let gone = NotificationId {
            source: None,
            id: "gone".to_owned(),
        };
        assert!(all.target(&gone).is_none());
    }
}
