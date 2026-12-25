//! The only admission gate for work an install or idle restart must not cut off.

use super::{
    Arc, Gate, InstallAction, MutexGuard, PoisonError, UpdateRestart, UpdateState, Updates,
};

/// Work accepted but not yet visible in the daemon's own count.
#[derive(Debug)]
#[must_use = "work counts as coming in only while this is held"]
pub struct Admitted(Arc<Updates>);

impl Drop for Admitted {
    /// Releases this admission and wakes an installer when the last recording finishes.
    fn drop(&mut self) {
        let mut gate = self.0.gate();
        gate.admitted -= 1;
        if gate.admitted == 0 {
            self.0.drained.notify_all();
        }
    }
}

impl Updates {
    /// Admits work until it is counted, or refuses while installing or permanently stopping.
    pub fn admit(self: &Arc<Self>) -> Option<Admitted> {
        let mut gate = self.gate();
        if gate.stopped || self.state.borrow().state == UpdateState::Installing {
            return None;
        }
        gate.admitted += 1;
        Some(Admitted(Arc::clone(self)))
    }

    /// Returns whether this daemon has stopped taking work permanently.
    pub fn is_stopping(&self) -> bool {
        self.gate().stopped
    }

    /// Stops permanently if no install, admitted work or `busy` work remains.
    /// `busy` runs under the gate and must never call back into this worker.
    pub fn stop_if_idle(&self, busy: impl FnOnce() -> usize) -> bool {
        let mut gate = self.gate();
        if gate.stopped {
            return true;
        }
        if self.state.borrow().state == UpdateState::Installing || gate.admitted != 0 || busy() != 0
        {
            return false;
        }
        self.close(&mut gate);
        true
    }

    /// Closes the locked `gate` permanently and wakes cancellation and drain waiters.
    pub(super) fn close(&self, gate: &mut Gate) {
        gate.stopped = true;
        self.drained.notify_all();
        self.cancel.send_replace(true);
    }
}

/// Checks whether `approved` covers `count` and nothing remains `recording`.
/// Returns the new count first, otherwise a recording deadline failure.
pub(super) fn approve(approved: u32, recording: usize, count: usize) -> Result<(), UpdateRestart> {
    if !u32::try_from(count).is_ok_and(|count| count <= approved) {
        Err(UpdateRestart::TurnsRunning { count })
    } else if recording != 0 {
        Err(UpdateRestart::Failed {
            reason: "A prompt did not finish recording before the update deadline.".into(),
        })
    } else {
        Ok(())
    }
}

impl Updates {
    /// Closes admission for `action` on `version`, then counts `busy` outside the gate.
    /// Returns the generation and whether to install live, or a stale, cancelled or busy refusal.
    pub(super) fn reserve(
        &self,
        version: &str,
        action: InstallAction,
        busy: impl FnOnce() -> usize,
    ) -> Result<(u64, bool), UpdateRestart> {
        let gate = self.gate();
        let generation = self.reservable(&gate, version)?;
        if action == InstallAction::Defer || (action == InstallAction::Hint && gate.desktops != 0) {
            return Ok((generation, false));
        }
        self.state
            .send_modify(|snapshot| snapshot.state = UpdateState::Installing);
        let recording = self.drain(gate, generation);
        let count = recording.max(busy());
        let gate = self.gate();
        if gate.stopped {
            return Err(UpdateRestart::Unavailable);
        }
        let live = if gate.generation != generation {
            Err(UpdateRestart::Unavailable)
        } else if action == InstallAction::Hint && gate.desktops != 0 {
            Ok(false)
        } else {
            let approved = match action {
                InstallAction::Restart { approved, .. } => approved,
                _ => 0,
            };
            match approve(approved, recording, count) {
                Err(UpdateRestart::TurnsRunning { .. }) if action == InstallAction::Hint => {
                    Ok(false)
                }
                answer => answer.map(|()| true),
            }
        };
        if live == Ok(true) {
            self.state
                .send_modify(|snapshot| snapshot.last_install_error = None);
        } else {
            self.restore_ready(version);
        }
        live.map(|live| (generation, live))
    }

    /// Checks `gate` for an enabled offer of `version`; returns its generation or the refusal.
    fn reservable(&self, gate: &Gate, version: &str) -> Result<u64, UpdateRestart> {
        let snapshot = self.state.borrow();
        if gate.stopped || !snapshot.automatic_updates || snapshot.state == UpdateState::Installing
        {
            return Err(UpdateRestart::Unavailable);
        }
        if snapshot.state
            != (UpdateState::Ready {
                version: version.to_owned(),
            })
        {
            return Err(UpdateRestart::Stale);
        }
        Ok(gate.generation)
    }

    /// Releases `gate` after admitted work drains or the deadline or `generation` changes.
    /// Returns the number of pieces still recording.
    fn drain(&self, gate: MutexGuard<'_, Gate>, generation: u64) -> usize {
        let (gate, _) = self
            .drained
            .wait_timeout_while(gate, self.admission_limit, |gate| {
                gate.admitted != 0 && !gate.stopped && gate.generation == generation
            })
            .unwrap_or_else(PoisonError::into_inner);
        gate.admitted
    }
}

impl Updates {
    /// Restores a verified version after local admission refuses or defers it.
    pub(super) fn restore_ready(&self, version: &str) {
        self.state.send_modify(|snapshot| {
            snapshot.state = if snapshot.automatic_updates {
                UpdateState::Ready {
                    version: version.to_owned(),
                }
            } else {
                snapshot.last_install_error = None;
                UpdateState::Idle
            };
        });
    }

}

impl Updates {
    /// Runs real install admission for `version` without staging or exchanging files.
    /// Returns true for an admitted live `action` or false for deferral.
    ///
    /// # Errors
    ///
    /// Returns the stale, cancelled or busy refusal if the action cannot proceed.
    #[cfg(feature = "test-support")]
    pub fn reserve_for_test(
        &self,
        version: &str,
        action: InstallAction,
        busy: impl FnOnce() -> usize,
    ) -> Result<bool, UpdateRestart> {
        self.reserve(version, action, busy).map(|(_, live)| live)
    }

}
