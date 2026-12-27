//! What an automation's row shows: off, on, changed or failing (ADR 0250).
//! Pure: the daemon feeds it the stored approval and the latest run.

use serde::{Deserialize, Serialize};

/// The state of one declared automation on one Environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutomationState {
    /// The user hasn't turned it on, or turned it off.
    Off,
    /// It is on and its last run, if any, didn't fail.
    On,
    /// It was on, but the declared `command` no longer matches the one the
    /// user enabled: it is off until enabled again (security rule 2).
    Changed,
    /// It is on and its latest run failed, fetch failures included; it stays
    /// so until a run succeeds.
    Failing,
    /// It is on, but the Issue links picked in the app aren't the ones the user
    /// turned this pickup on with: it starts nothing until they are again, or
    /// until it is enabled again (ADR 0278).
    LinksChanged,
    /// A run found that the pickup's forge issues come from another repository
    /// than the one the user turned it on for: it is off until enabled again
    /// (ADR 0280).
    RepositoryChanged,
}

impl AutomationState {
    /// Whether the daemon fires it: only `On` and `Failing` run.
    #[must_use]
    pub const fn runs(self) -> bool {
        matches!(self, Self::On | Self::Failing)
    }

    /// Whether it is off because what the user approved is no longer what would
    /// run.
    #[must_use]
    pub const fn changed(self) -> bool {
        matches!(
            self,
            Self::Changed | Self::LinksChanged | Self::RepositoryChanged
        )
    }
}

/// What an automation shows the user, as an approval keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint {
    /// Of its command, or of its ready marker and prompt.
    pub action: [u8; 32],
    /// Of the Issue links picked in the app, or of there being none; `None` for
    /// a command, and for a pickup approved before links were.
    pub links: Option<[u8; 32]>,
    /// Of the repository a pickup's forge issues come from, or of there being
    /// none. An approval has it for every pickup turned on since it was
    /// recorded. What is declared has it only once the repository was read, so
    /// `None` there compares nothing.
    pub repository: Option<[u8; 32]>,
}

impl Fingerprint {
    /// Whether this, as approved, is for the repository of `declared`. A pickup
    /// approved without a repository covers none.
    fn names_repository(&self, declared: Self) -> bool {
        match declared.repository {
            Some(read) => self.repository == Some(read),
            None => declared.links.is_none() || self.repository.is_some(),
        }
    }
}

/// What was approved on this Environment and the time it was enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Approval {
    /// What the user was shown.
    pub fingerprint: Fingerprint,
    /// When they turned it on, in milliseconds since the Unix epoch.
    pub enabled_at: i64,
    /// A fetch saw the declared command differ from the approved one; only
    /// turning it on again clears it, whatever the declaration says since.
    pub invalidated: bool,
    /// A run found another repository than the approved one; only turning it on
    /// again clears it, also when the remote is changed back.
    pub moved: bool,
}

impl Approval {
    /// Whether this approval still covers what has the fingerprint `declared`:
    /// no fetch has seen it change and it is what was approved.
    #[must_use]
    pub fn approves(&self, declared: Fingerprint) -> bool {
        !self.invalidated
            && !self.moved
            && self.fingerprint.action == declared.action
            && self.fingerprint.links == declared.links
            && self.fingerprint.names_repository(declared)
    }

    /// When the interval counts from, in milliseconds since the Unix epoch:
    /// `last_fired`, or the enable time when it never fired.
    #[must_use]
    pub fn since(&self, last_fired: Option<i64>) -> i64 {
        last_fired.unwrap_or(self.enabled_at)
    }
}

/// The state of an automation that shows what has the fingerprint `declared`:
/// `approval` is what the user approved, `None` when they haven't enabled it, and
/// `failing` whether a run failed and none has succeeded since.
#[must_use]
pub fn state_of(
    declared: Fingerprint,
    approval: Option<Approval>,
    failing: bool,
) -> AutomationState {
    match approval {
        None => AutomationState::Off,
        Some(approval) if approval.fingerprint.action != declared.action => {
            AutomationState::Changed
        }
        Some(approval) if approval.moved => AutomationState::RepositoryChanged,
        Some(approval) if approval.invalidated => AutomationState::Changed,
        Some(approval) if approval.fingerprint.links != declared.links => {
            AutomationState::LinksChanged
        }
        Some(approval) if !approval.fingerprint.names_repository(declared) => {
            AutomationState::Changed
        }
        Some(_) if failing => AutomationState::Failing,
        Some(_) => AutomationState::On,
    }
}

#[cfg(test)]
mod tests {
    use super::{Approval, AutomationState, Fingerprint, state_of};
    use crate::automation::declaration::{command_fingerprint, repository_fingerprint};

    /// An approval of `echo hi`, turned on at 100.
    ///
    /// # Arguments
    ///
    /// * `invalidated` - whether a fetch saw the command change.
    ///
    /// # Returns
    ///
    /// The approval.
    fn approval(invalidated: bool) -> Approval {
        Approval {
            fingerprint: command_fingerprint("echo hi"),
            enabled_at: 100,
            invalidated,
            moved: false,
        }
    }

    #[test]
    fn approval_covers_only_the_unchanged_command() {
        let same = command_fingerprint("echo hi");
        let other = command_fingerprint("echo ho");
        assert!(approval(false).approves(same));
        assert!(!approval(false).approves(other));
        assert!(!approval(true).approves(same));
        assert!(!approval(true).approves(other));
    }

    #[test]
    fn since_prefers_even_a_zero_or_earlier_firing() {
        assert_eq!(approval(false).since(None), 100);
        assert_eq!(approval(false).since(Some(0)), 0);
        assert_eq!(approval(false).since(Some(99)), 99);
        assert_eq!(approval(false).since(Some(101)), 101);
    }

    #[test]
    fn an_automation_nobody_enabled_is_off() {
        let declared = command_fingerprint("echo hi");
        assert_eq!(state_of(declared, None, false), AutomationState::Off);
        assert_eq!(state_of(declared, None, true), AutomationState::Off);
    }

    #[test]
    fn a_changed_command_is_changed_whatever_the_last_run_did() {
        let declared = command_fingerprint("echo ho");
        assert_eq!(
            state_of(declared, Some(approval(false)), true),
            AutomationState::Changed
        );
    }

    #[test]
    fn an_enabled_automation_is_failing_until_a_run_succeeds() {
        let print = command_fingerprint("echo hi");
        assert_eq!(
            state_of(print, Some(approval(false)), true),
            AutomationState::Failing
        );
        assert_eq!(
            state_of(print, Some(approval(false)), false),
            AutomationState::On
        );
        assert!(AutomationState::Failing.runs());
        assert!(!AutomationState::Changed.runs());
        assert!(!AutomationState::Off.runs());
    }

    #[test]
    fn links_that_changed_are_named_unless_the_declaration_changed_too() {
        let pickup = |action, links| Fingerprint {
            action: [action; 32],
            links: Some([links; 32]),
            repository: None,
        };
        let on = Approval {
            fingerprint: Fingerprint {
                repository: Some([9; 32]),
                ..pickup(1, 1)
            },
            ..approval(false)
        };
        let state = |declared| state_of(declared, Some(on), true);
        assert_eq!(state(pickup(1, 1)), AutomationState::Failing);
        assert_eq!(state(pickup(1, 2)), AutomationState::LinksChanged);
        assert_eq!(state(pickup(2, 2)), AutomationState::Changed);
        assert!(!AutomationState::LinksChanged.runs());
        assert!(!on.approves(pickup(1, 2)));
    }

    #[test]
    fn a_pickup_is_approved_for_one_repository_and_none_is_a_value_of_its_own() {
        let declared = |repository: Option<Option<&str>>| Fingerprint {
            action: [1; 32],
            links: Some([1; 32]),
            repository: repository.map(repository_fingerprint),
        };
        let approved = |repository| Approval {
            fingerprint: declared(repository),
            ..approval(false)
        };
        let (named, nowhere) = (approved(Some(Some("a/b"))), approved(Some(None)));
        assert!(named.approves(declared(Some(Some("a/b")))));
        assert!(!named.approves(declared(Some(Some("a/c")))));
        assert!(!named.approves(declared(Some(None))));
        assert!(nowhere.approves(declared(Some(None))));
        assert!(!nowhere.approves(declared(Some(Some("")))));
        assert!(named.approves(declared(None)));
        assert!(!approved(None).approves(declared(None)));
        assert_eq!(
            state_of(declared(None), Some(approved(None)), false),
            AutomationState::Changed
        );
    }

    #[test]
    fn a_moved_repository_is_named_until_it_is_turned_on_again() {
        let print = command_fingerprint("echo hi");
        let moved = Approval {
            moved: true,
            ..approval(true)
        };
        assert_eq!(
            state_of(print, Some(moved), false),
            AutomationState::RepositoryChanged
        );
        assert!(!moved.approves(print));
        assert!(!AutomationState::RepositoryChanged.runs());
        assert!(AutomationState::RepositoryChanged.changed());
    }

    /// A reverted command stays changed once a fetch has seen it differ.
    #[test]
    fn a_command_reverted_after_a_change_stays_changed_until_enabled_again() {
        let print = command_fingerprint("echo hi");
        assert_eq!(
            state_of(print, Some(approval(true)), false),
            AutomationState::Changed
        );
    }
}
