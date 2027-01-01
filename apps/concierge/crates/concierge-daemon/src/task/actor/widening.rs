//! Changes to what the Task can do: its Project, Access level, Grants and
//! Connectors, which its `claude` takes only when it starts (ADR 0083).
//!
//! A change that widens what the Task can do doesn't stop Claude. It is
//! recorded at once, the turn at work finishes as it began, Subagents
//! included, and `claude` starts again with the change before the next
//! message. Until then subscribers hear that it waits. A change that
//! narrows it stops Claude at once, since the user means it to take effect
//! now, and the history says the turn stopped, with a way to continue.

use concierge_event::NoticeRemedy;
use concierge_protocol::{Update, WaitingChange};

use super::{Actor, Slot};

/// Whether two widening changes are of the same kind, so the later one
/// replaces the earlier: the same Grant, say, or any two Access levels.
pub(super) fn same_kind(earlier: WaitingChange, later: WaitingChange) -> bool {
    match (earlier, later) {
        (WaitingChange::Grant { grant: earlier }, WaitingChange::Grant { grant: later }) => {
            earlier == later
        }
        (earlier, later) => std::mem::discriminant(&earlier) == std::mem::discriminant(&later),
    }
}

/// What the history says when a change that narrows what the Task can do
/// stopped `agent` at work: `reason` says what changed.
fn stopped_notice(agent: &str, reason: &str) -> String {
    format!("{agent} stopped because {reason}.")
}

impl Actor {
    /// Makes way for a change that narrows what the Task can do, before it
    /// is recorded: a running `claude` winds down with what it had, so what
    /// it says until it ends is recorded before the change. Returns whether
    /// that stopped Claude at work, for [`Actor::narrowed`]. A `claude`
    /// that is still starting says nothing, and [`Actor::narrowed`] starts
    /// it again. The agents the Task's agent started stop with it, whether
    /// it runs or not. What they answered before is still told when it doesn't.
    pub(super) async fn stop_for_narrowing(&mut self) -> bool {
        let working = self.is_working();
        if matches!(self.session, Slot::Running(_)) {
            self.stop_session().await;
            return working;
        }
        let cut_off = self.agents.is_running();
        self.close_agents().await;
        cut_off
    }

    /// A change that narrows what the Task can do was recorded. If it
    /// stopped Claude at work, `stopped` from
    /// [`Actor::stop_for_narrowing`], the history says so after the
    /// change, with `reason`, and offers to continue.
    pub(super) async fn narrowed(&mut self, stopped: bool, reason: &str) {
        if self.start_again().await {
            return;
        }
        if stopped {
            self.notice_with(
                stopped_notice(self.task.harness().agent(), reason),
                Some(NoticeRemedy::Continue),
            )
            .await;
        }
    }

    /// `change`, which widens what the Task can do, was recorded. A
    /// running `claude` keeps going without it, and starts again with it
    /// before the next message.
    pub(super) async fn widened(&mut self, change: WaitingChange) {
        if self.start_again().await || !matches!(self.session, Slot::Running(_)) {
            return;
        }
        self.stale.widen(change);
        self.tell_waiting();
    }

    /// A `claude` that is still starting after a change was recorded has
    /// had no message, so nothing of Claude's is lost: its start goes again
    /// at once, with what the Task can do now, and the messages waiting for
    /// it keep waiting. Returns whether one was starting.
    async fn start_again(&mut self) -> bool {
        if !matches!(self.session, Slot::Starting(_)) {
            return false;
        }
        // Dropping the start aborts it.
        self.session = Slot::Stopped;
        self.start_session().await;
        true
    }

    /// The changes that wait for the turn: those the running `claude`
    /// doesn't have, while the Task works. Once it is idle, they take effect
    /// with the next message, and nothing waits any more.
    pub(super) fn waiting(&self) -> Vec<WaitingChange> {
        if self.is_working() {
            self.stale.widened.clone()
        } else {
            Vec::new()
        }
    }

    /// Tells subscribers which changes wait for the turn, if that changed
    /// since they last heard.
    pub(super) fn tell_waiting(&mut self) {
        let changes = self.waiting();
        if changes == self.waiting_told {
            return;
        }
        self.waiting_told.clone_from(&changes);
        self.broadcast(&Update::WaitingChanged { changes });
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, Grant, ProjectId};
    use concierge_protocol::WaitingChange;
    use uuid::Uuid;

    use super::{same_kind, stopped_notice};

    #[test]
    fn a_later_change_replaces_an_earlier_one_of_its_kind() {
        let project = WaitingChange::Project {
            project: ProjectId::from_uuid(Uuid::from_u128(1)),
        };
        let level = |level| WaitingChange::AccessLevel { level };
        let grant = |grant| WaitingChange::Grant { grant };

        assert!(same_kind(
            level(AccessLevel::HomeAccess),
            level(AccessLevel::FullAccess)
        ));
        assert!(same_kind(
            WaitingChange::Connectors,
            WaitingChange::Connectors
        ));
        assert!(same_kind(
            grant(Grant::BrowserControl),
            grant(Grant::BrowserControl)
        ));
        assert!(!same_kind(
            grant(Grant::BrowserControl),
            grant(Grant::ComputerUse)
        ));
        assert!(!same_kind(project, level(AccessLevel::FullAccess)));
        assert!(same_kind(WaitingChange::Writable, WaitingChange::Writable));
        assert!(!same_kind(
            WaitingChange::Writable,
            WaitingChange::Connectors
        ));
    }

    #[test]
    fn the_notice_says_why_claude_stopped() {
        assert_eq!(
            stopped_notice("Claude", "the Task moved out of its Project"),
            "Claude stopped because the Task moved out of its Project."
        );
    }
}
