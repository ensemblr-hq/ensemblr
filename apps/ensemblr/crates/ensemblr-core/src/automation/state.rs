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
    /// It was on, but the Issue links picked in the app are no longer the ones
    /// in effect when the user turned this pickup on: it is off until enabled
    /// again, as `Changed` is (ADR 0278).
    LinksChanged,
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
        matches!(self, Self::Changed | Self::LinksChanged)
    }
}

/// What an automation shows the user, as an approval keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fingerprint {
    /// Of its command, or of its ready marker and prompt.
    pub action: [u8; 32],
    /// Of the Issue links picked in the app, or of there being none; `None` for
    /// a command, and for a pickup approved over other links than are in effect
    /// since.
    pub links: Option<[u8; 32]>,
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
}

impl Approval {
    /// Whether this approval still covers what has the fingerprint `declared`:
    /// no fetch has seen it change and it is what was approved.
    #[must_use]
    pub fn approves(&self, declared: Fingerprint) -> bool {
        !self.invalidated && self.fingerprint == declared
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
        Some(approval)
            if approval.invalidated || approval.fingerprint.action != declared.action =>
        {
            AutomationState::Changed
        }
        Some(approval) if approval.fingerprint.links != declared.links => {
            AutomationState::LinksChanged
        }
        Some(_) if failing => AutomationState::Failing,
        Some(_) => AutomationState::On,
    }
}

#[cfg(test)]
mod tests {
    use super::{Approval, AutomationState, Fingerprint, state_of};
    use crate::automation::declaration::command_fingerprint;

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
        };
        let on = Approval {
            fingerprint: pickup(1, 1),
            ..approval(false)
        };
        let state = |declared| state_of(declared, Some(on), true);
        assert_eq!(state(pickup(1, 1)), AutomationState::Failing);
        assert_eq!(state(pickup(1, 2)), AutomationState::LinksChanged);
        assert_eq!(state(pickup(2, 2)), AutomationState::Changed);
        assert!(!AutomationState::LinksChanged.runs());
        assert!(!on.approves(pickup(1, 2)));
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
