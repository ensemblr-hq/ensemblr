//! How long to wait before trying the Sync server again, for the push socket
//! and for the sync rounds.

use std::time::Duration;

/// The first wait before trying again.
const FIRST_WAIT: Duration = Duration::from_secs(1);

/// The longest wait between tries.
const LONGEST_WAIT: Duration = Duration::from_mins(1);

/// The waits between tries: doubling from one second up to a minute, each
/// somewhere between half and all of it, so Machines that lost the server
/// together don't come back together.
#[derive(Debug)]
pub(crate) struct Backoff {
    wait: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self { wait: FIRST_WAIT }
    }
}

impl Backoff {
    /// How long to wait now. The next wait is twice as long.
    pub(crate) fn next_wait(&mut self) -> Duration {
        let wait = self.wait;
        self.wait = (wait * 2).min(LONGEST_WAIT);
        let mut random = [0; 4];
        // Without randomness every wait is the full one, which still works.
        let fraction = getrandom::fill(&mut random).map_or(1.0, |()| {
            f64::from(u32::from_le_bytes(random)) / f64::from(u32::MAX)
        });
        wait.mul_f64(0.5 + fraction / 2.0)
    }

    /// The server answered: the next failure waits the shortest time again.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Backoff, FIRST_WAIT, LONGEST_WAIT};

    #[test]
    fn the_waits_double_up_to_a_minute_with_jitter() {
        let mut backoff = Backoff::default();
        let mut full = FIRST_WAIT;
        for _ in 0..10 {
            let wait = backoff.next_wait();
            assert!(wait >= full / 2 && wait <= full, "{wait:?} for {full:?}");
            full = (full * 2).min(LONGEST_WAIT);
        }
        assert_eq!(full, LONGEST_WAIT);
        assert!(backoff.next_wait() <= Duration::from_mins(1));
    }

    #[test]
    fn a_reset_starts_the_waits_over() {
        let mut backoff = Backoff::default();
        for _ in 0..5 {
            backoff.next_wait();
        }

        backoff.reset();

        assert!(backoff.next_wait() <= FIRST_WAIT);
    }
}
