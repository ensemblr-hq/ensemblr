//! What an automation's row shows: off, on, changed or failing (ADR 0250).
//! Pure: the daemon feeds it the stored fingerprint and the latest run.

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
}

impl AutomationState {
    /// Whether the daemon fires it: only `On` and `Failing` run.
    #[must_use]
    pub const fn runs(self) -> bool {
        matches!(self, Self::On | Self::Failing)
    }
}

/// The state of an automation whose declared command has fingerprint
/// `declared`.
///
/// `enabled` is the fingerprint stored when the user enabled it, `None` when
/// they haven't, and `latest_failed` whether its latest finished run failed.
#[must_use]
pub fn state_of(
    declared: [u8; 32],
    enabled: Option<[u8; 32]>,
    latest_failed: bool,
) -> AutomationState {
    match enabled {
        None => AutomationState::Off,
        Some(approved) if approved != declared => AutomationState::Changed,
        Some(_) if latest_failed => AutomationState::Failing,
        Some(_) => AutomationState::On,
    }
}

#[cfg(test)]
mod tests {
    use super::{AutomationState, state_of};
    use crate::automation::declaration::command_fingerprint;

    #[test]
    fn an_automation_nobody_enabled_is_off() {
        let declared = command_fingerprint("echo hi");
        assert_eq!(state_of(declared, None, false), AutomationState::Off);
        assert_eq!(state_of(declared, None, true), AutomationState::Off);
    }

    #[test]
    fn a_changed_command_is_changed_whatever_the_last_run_did() {
        let enabled = command_fingerprint("echo hi");
        let declared = command_fingerprint("echo ho");
        assert_eq!(
            state_of(declared, Some(enabled), true),
            AutomationState::Changed
        );
    }

    #[test]
    fn an_enabled_automation_is_failing_until_a_run_succeeds() {
        let print = command_fingerprint("echo hi");
        assert_eq!(state_of(print, Some(print), true), AutomationState::Failing);
        assert_eq!(state_of(print, Some(print), false), AutomationState::On);
        assert!(AutomationState::Failing.runs());
        assert!(!AutomationState::Changed.runs());
        assert!(!AutomationState::Off.runs());
    }
}
