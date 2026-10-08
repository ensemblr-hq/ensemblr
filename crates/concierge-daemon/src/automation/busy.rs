//! Which Automations' own Runs may still be writing into their watched
//! Folder (ADR 0021).
//!
//! A Run that writes into the Folder its Automation watches would start
//! itself again. A change is the Run's own while its Task works, and for a
//! quiet spell after: inotify delivers the last writes a moment after the
//! Task stops. [`Busy`] remembers, per Automation, until when changes are
//! the Run's own.

use std::collections::HashMap;

use concierge_core::AutomationId;
use tokio::time::Instant;

use super::watch::QUIET;

/// Until when each Automation's changes are its Run's own.
#[derive(Debug, Default)]
pub(super) struct Busy {
    until: HashMap<AutomationId, Instant>,
}

impl Busy {
    /// Notes that `automation`'s Run is at work at `now`: its changes are
    /// its own until [`QUIET`] after the last time this is said.
    pub(super) fn at_work(&mut self, automation: AutomationId, now: Instant) {
        self.until.insert(automation, now + QUIET);
    }

    /// Whether `automation`'s change at `now` is its Run's own, given
    /// whether the Run is at work now.
    pub(super) fn is_busy(
        &mut self,
        automation: AutomationId,
        now: Instant,
        run_at_work: bool,
    ) -> bool {
        if run_at_work {
            self.at_work(automation, now);
            return true;
        }
        self.until
            .get(&automation)
            .is_some_and(|until| now < *until)
    }

    /// The Automations whose Runs were at work lately.
    pub(super) fn automations(&self) -> Vec<AutomationId> {
        self.until.keys().copied().collect()
    }

    /// Forgets every Automation whose quiet spell is over at `now`.
    pub(super) fn expire(&mut self, now: Instant) {
        self.until.retain(|_, until| now < *until);
    }

    /// Whether any Automation is being remembered.
    pub(super) fn is_empty(&self) -> bool {
        self.until.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use uuid::Uuid;

    use super::*;

    fn automation() -> AutomationId {
        AutomationId::from_uuid(Uuid::now_v7())
    }

    #[test]
    fn changes_are_a_runs_own_while_it_works_and_for_a_quiet_spell_after() {
        let mut busy = Busy::default();
        let id = automation();
        let start = Instant::now();

        assert!(!busy.is_busy(id, start, false));
        assert!(busy.is_busy(id, start, true));
        // The Task stopped working at `start`; late events arrive now.
        let almost = start + QUIET - Duration::from_millis(1);
        assert!(busy.is_busy(id, almost, false));
        assert!(!busy.is_busy(id, start + QUIET, false));
    }

    #[test]
    fn work_seen_later_extends_the_quiet_spell() {
        let mut busy = Busy::default();
        let id = automation();
        let start = Instant::now();
        busy.at_work(id, start);

        busy.at_work(id, start + Duration::from_secs(60));

        assert!(busy.is_busy(id, start + Duration::from_secs(61), false));
        assert!(!busy.is_busy(id, start + Duration::from_secs(63), false));
    }

    #[test]
    fn a_spell_that_is_over_is_forgotten() {
        let mut busy = Busy::default();
        let id = automation();
        let start = Instant::now();
        busy.at_work(id, start);

        busy.expire(start + QUIET - Duration::from_millis(1));
        assert!(!busy.is_empty());
        busy.expire(start + QUIET);

        assert!(busy.is_empty());
    }
}
