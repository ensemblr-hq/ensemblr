//! Whether the daemon still takes new work, and the work it is taking in
//! right now (ADR 0025).
//!
//! A message being sent or a Run being started isn't yet a Task at work: it
//! is recorded first and turns the Task's status to `Working` a moment
//! later. A restart that waits for idle Tasks would cut such a turn off if
//! it looked at the statuses alone. Each one holds an [`Admitted`] until
//! its Task shows as working, and [`Admissions::close_if_idle`] closes the
//! door only when nothing is admitted and nothing is busy, under one lock,
//! so nothing slips in between the look and the close.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use concierge_protocol::UpdateRestart;
use ensemblr_update::daemon::check_approval;

/// How long an update gives admitted work to finish recording.
const UPDATE_WAIT: Duration = Duration::from_secs(10);
/// Rechecks the updater's independent cancellation signal while work is draining.
const UPDATE_POLL: Duration = Duration::from_millis(50);

/// The door new work comes in by.
#[derive(Debug, Default)]
pub(crate) struct Admissions {
    state: Arc<Mutex<State>>,
    settled: Arc<Condvar>,
}

#[derive(Debug, Default)]
struct State {
    /// Set once the daemon stops taking new work, for good.
    closed: bool,
    update_reserved: bool,
    /// How much work is coming in now.
    in_flight: usize,
}

/// Work that came in while the door was open. It counts as coming in until
/// it is dropped.
#[derive(Debug)]
#[must_use = "work counts as coming in only while this is held"]
pub(crate) struct Admitted {
    state: Arc<Mutex<State>>,
    settled: Arc<Condvar>,
}

impl Drop for Admitted {
    /// Releases this prompt and wakes a waiting update.
    fn drop(&mut self) {
        let mut state = lock(&self.state);
        state.in_flight = state.in_flight.saturating_sub(1);
        self.settled.notify_all();
    }
}

/// Why work could not be admitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    Stopping,
    Updating,
}

impl From<Refusal> for concierge_protocol::Failure {
    /// Converts admission's refusal into the request's retry message.
    fn from(_refusal: Refusal) -> Self {
        Self::new(
            concierge_protocol::FailureKind::Internal,
            "Concierge is restarting. Send it again in a moment.",
        )
    }
}

impl Admissions {
    /// Lets work in, or `None` once the daemon stops taking it.
    #[cfg(test)]
    pub(crate) fn admit(&self, allowed: impl FnOnce() -> bool) -> Option<Admitted> {
        self.try_admit(allowed).ok()
    }

    /// Admits work if the daemon is taking it, distinguishing a temporary update from shutdown.
    pub(crate) fn try_admit(&self, allowed: impl FnOnce() -> bool) -> Result<Admitted, Refusal> {
        let mut state = lock(&self.state);
        if state.closed {
            return Err(Refusal::Stopping);
        }
        if state.update_reserved || !allowed() {
            return Err(Refusal::Updating);
        }
        state.in_flight += 1;
        Ok(Admitted {
            state: Arc::clone(&self.state),
            settled: Arc::clone(&self.settled),
        })
    }

    /// Whether the daemon has stopped taking new work.
    pub(crate) fn is_closed(&self) -> bool {
        lock(&self.state).closed
    }

    /// Stops taking new work, whatever is under way.
    pub(crate) fn close(&self) {
        lock(&self.state).closed = true;
        self.settled.notify_all();
    }

    /// Stops taking new work if nothing is coming in and `busy` says no
    /// Task is at work. Answers whether it closed.
    pub(crate) fn close_if_idle(&self, busy: impl FnOnce() -> usize) -> bool {
        let mut state = lock(&self.state);
        if state.closed {
            return true;
        }
        if state.update_reserved || state.in_flight > 0 || busy() > 0 {
            return false;
        }
        state.closed = true;
        true
    }

    /// Reserves admission while an install is checked and swapped. The current
    /// `busy` count must fit `approved`, and `cancelled` stops the recording wait.
    pub(crate) fn reserve_update(
        &self,
        approved: u32,
        busy: impl FnOnce() -> usize,
        cancelled: impl Fn() -> bool,
    ) -> Result<UpdateReservation, UpdateRestart> {
        let mut state = lock(&self.state);
        state.update_reserved = true;
        let deadline = Instant::now() + UPDATE_WAIT;
        while state.in_flight > 0 && !state.closed && !cancelled() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            (state, _) = self
                .settled
                .wait_timeout(state, left.min(UPDATE_POLL))
                .unwrap_or_else(PoisonError::into_inner);
        }
        let allowed = if state.closed || cancelled() {
            Err(UpdateRestart::Unavailable)
        } else if state.in_flight > 0 && approved > 0 {
            Err(UpdateRestart::Failed {
                reason: "A prompt did not finish recording before the update deadline.".into(),
            })
        } else {
            check_approval(approved, state.in_flight.max(busy()))
        };
        if let Err(error) = allowed {
            state.update_reserved = false;
            return Err(error);
        }
        Ok(UpdateReservation(Arc::clone(&self.state)))
    }
}

/// Holds the door closed until the install fails, defers, or commits.
pub(crate) struct UpdateReservation(Arc<Mutex<State>>);

impl UpdateReservation {
    /// Keeps admission closed permanently when `installed` commits a swap.
    pub(crate) fn finish(self, installed: bool) {
        if installed {
            lock(&self.0).closed = true;
        }
    }
}

impl Drop for UpdateReservation {
    /// Reopens update admission when the reservation ends.
    fn drop(&mut self) {
        lock(&self.0).update_reserved = false;
    }
}

fn lock(mutex: &Mutex<State>) -> MutexGuard<'_, State> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::{Admissions, UpdateRestart};

    /// The count after recording may exceed or fall below what the user approved.
    #[test]
    fn restart_reserves_only_the_current_approved_work() {
        for (approved, count, eligible) in
            [(1, 2, false), (2, 1, true), (0, 1, false), (0, 0, true)]
        {
            let admissions = Admissions::default();
            let result = admissions.reserve_update(approved, || count, || false);
            if eligible {
                assert!(matches!(
                    admissions.try_admit(|| true),
                    Err(super::Refusal::Updating)
                ));
                result.unwrap().finish(false);
            } else {
                assert!(
                    matches!(result, Err(UpdateRestart::TurnsRunning { count: actual }) if actual == count)
                );
            }
            assert!(admissions.try_admit(|| true).is_ok());
        }
    }

    #[test]
    fn a_forced_update_waits_for_work_still_being_recorded() {
        let admissions = std::sync::Arc::new(Admissions::default());
        let prompt = admissions.admit(|| true).unwrap();
        let waiting = std::sync::Arc::clone(&admissions);
        let update = std::thread::spawn(move || waiting.reserve_update(1, || 1, || false).unwrap());
        while !super::lock(&admissions.state).update_reserved {
            std::thread::yield_now();
        }
        assert!(!update.is_finished());
        drop(prompt);
        update.join().unwrap().finish(false);
    }

    #[test]
    fn an_update_refuses_work_until_the_reservation_is_released() {
        let admissions = Admissions::default();
        let reservation = admissions.reserve_update(0, || 0, || false).unwrap();

        assert!(matches!(
            admissions.try_admit(|| true),
            Err(super::Refusal::Updating)
        ));

        reservation.finish(false);
        assert!(admissions.try_admit(|| true).is_ok());

        let reservation = admissions.reserve_update(0, || 0, || false).unwrap();
        reservation.finish(true);
        assert!(matches!(
            admissions.try_admit(|| true),
            Err(super::Refusal::Stopping)
        ));
    }

    /// An unforced reservation cannot miss an acknowledged message coming in.
    #[test]
    fn a_message_racing_an_install_is_counted_or_refused() {
        use std::sync::Barrier;
        use std::sync::atomic::{AtomicBool, Ordering};

        let admissions = Admissions::default();
        let start = Barrier::new(2);
        let acknowledged = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let sender = scope.spawn(|| {
                start.wait();
                let Ok(_admitted) = admissions.try_admit(|| true) else {
                    return false;
                };
                acknowledged.store(true, Ordering::Relaxed);
                true
            });
            start.wait();
            let reservation = admissions.reserve_update(
                0,
                || usize::from(acknowledged.load(Ordering::Relaxed)),
                || false,
            );
            if sender.join().unwrap() {
                assert!(matches!(
                    reservation,
                    Err(UpdateRestart::TurnsRunning { count: 1 })
                ));
            } else {
                reservation.unwrap().finish(false);
            }
        });
    }

    #[test]
    fn work_coming_in_keeps_the_door_open_until_it_is_in() {
        let admissions = Admissions::default();
        let sending = admissions.admit(|| true).unwrap();

        assert!(!admissions.close_if_idle(|| 0));
        drop(sending);

        assert!(admissions.close_if_idle(|| 0));
        assert!(admissions.admit(|| true).is_none());
    }

    #[test]
    fn a_busy_task_keeps_the_door_open() {
        let admissions = Admissions::default();

        assert!(!admissions.close_if_idle(|| 1));
        assert!(admissions.admit(|| true).is_some());
        assert!(!admissions.is_closed());
    }

    #[test]
    fn closing_outright_refuses_new_work_even_with_work_under_way() {
        let admissions = Admissions::default();
        let _under_way = admissions.admit(|| true).unwrap();

        admissions.close();

        assert!(admissions.is_closed());
        assert!(admissions.admit(|| true).is_none());
        assert!(admissions.close_if_idle(|| 5));
    }
}
