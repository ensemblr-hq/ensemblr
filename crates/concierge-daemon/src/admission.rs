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

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The door new work comes in by.
#[derive(Debug, Default)]
pub(crate) struct Admissions {
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    /// Set once the daemon stops taking new work, for good.
    closed: bool,
    /// How much work is coming in now.
    in_flight: usize,
}

/// Work that came in while the door was open. It counts as coming in until
/// it is dropped.
#[derive(Debug)]
#[must_use = "work counts as coming in only while this is held"]
pub(crate) struct Admitted {
    state: Arc<Mutex<State>>,
}

impl Drop for Admitted {
    fn drop(&mut self) {
        let mut state = lock(&self.state);
        state.in_flight = state.in_flight.saturating_sub(1);
    }
}

impl Admissions {
    /// Lets work in, or `None` once the daemon stops taking it.
    pub(crate) fn admit(&self) -> Option<Admitted> {
        let mut state = lock(&self.state);
        if state.closed {
            return None;
        }
        state.in_flight += 1;
        Some(Admitted {
            state: Arc::clone(&self.state),
        })
    }

    /// Whether the daemon has stopped taking new work.
    pub(crate) fn is_closed(&self) -> bool {
        lock(&self.state).closed
    }

    /// Stops taking new work, whatever is under way.
    pub(crate) fn close(&self) {
        lock(&self.state).closed = true;
    }

    /// Stops taking new work if nothing is coming in and `busy` says no
    /// Task is at work. Answers whether it closed.
    pub(crate) fn close_if_idle(&self, busy: impl FnOnce() -> usize) -> bool {
        let mut state = lock(&self.state);
        if state.closed {
            return true;
        }
        if state.in_flight > 0 || busy() > 0 {
            return false;
        }
        state.closed = true;
        true
    }
}

fn lock(mutex: &Mutex<State>) -> MutexGuard<'_, State> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::Admissions;

    #[test]
    fn work_coming_in_keeps_the_door_open_until_it_is_in() {
        let admissions = Admissions::default();
        let sending = admissions.admit().unwrap();

        assert!(!admissions.close_if_idle(|| 0));
        drop(sending);

        assert!(admissions.close_if_idle(|| 0));
        assert!(admissions.admit().is_none());
    }

    #[test]
    fn a_busy_task_keeps_the_door_open() {
        let admissions = Admissions::default();

        assert!(!admissions.close_if_idle(|| 1));
        assert!(admissions.admit().is_some());
        assert!(!admissions.is_closed());
    }

    #[test]
    fn closing_outright_refuses_new_work_even_with_work_under_way() {
        let admissions = Admissions::default();
        let _under_way = admissions.admit().unwrap();

        admissions.close();

        assert!(admissions.is_closed());
        assert!(admissions.admit().is_none());
        assert!(admissions.close_if_idle(|| 5));
    }
}
