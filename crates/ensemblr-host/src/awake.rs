//! Noticing that the Machine slept. [`std::time::Instant`], and every tokio
//! timer with it, stands still while it does.

use std::pin::pin;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use rustix::time::{ClockId, clock_gettime};

/// The clock that also counts the time a Machine sleeps, which [`Instant`]
/// doesn't.
#[cfg(target_os = "linux")]
const COUNTS_SLEEP: ClockId = ClockId::Boottime;
/// The clock that also counts the time a Machine sleeps, which [`Instant`]
/// doesn't. The system also keeps this one in step with real time, and rustix
/// has none for macOS that it doesn't, so the two drift apart by seconds over
/// days without any sleep.
#[cfg(target_os = "macos")]
const COUNTS_SLEEP: ClockId = ClockId::Monotonic;

/// How much [`slept`] has to grow to count as a sleep. The drift of the two
/// clocks adds up to that much only over days, so compare readings taken close
/// together. It can hide a sleep shorter than this.
pub const SLEEP: Duration = Duration::from_secs(5);

/// How long [`rest`] and [`unless_slept`] go without looking at the clocks, and
/// so how late they notice a wake.
const STEP: Duration = Duration::from_secs(1);

/// The clock that counts sleep less the one that doesn't: it grows by the time
/// the Machine sleeps, whatever the wall clock does, and otherwise moves only
/// by the drift between the two. Only the difference of two readings means
/// anything.
#[must_use]
pub fn slept() -> Duration {
    /// Where the clock that doesn't count sleep starts, once for the process.
    static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);
    let started = *STARTED;
    let now = clock_gettime(COUNTS_SLEEP);
    let counting = Duration::new(
        u64::try_from(now.tv_sec).unwrap_or_default(),
        u32::try_from(now.tv_nsec).unwrap_or_default(),
    );
    counting.saturating_sub(started.elapsed())
}

/// Runs `work`, looking at `slept` every second and once `work` ends. Returns
/// its output, or `None` when the Machine slept meanwhile: `work` is dropped
/// then, whatever it came to, so that the caller can start it over. Needs a
/// tokio runtime with timers.
pub async fn unless_slept<T>(
    work: impl Future<Output = T>,
    slept: impl Fn() -> Duration,
) -> Option<T> {
    let since = slept();
    let mut work = pin!(work);
    loop {
        let done = tokio::time::timeout(STEP, work.as_mut()).await;
        if slept().saturating_sub(since) >= SLEEP {
            return None;
        }
        if let Ok(output) = done {
            return Some(output);
        }
    }
}

/// A pause of `pause` that a wake cuts short, after an attempt that started
/// when [`slept`] said `since`. Returns whether the Machine slept since then,
/// which ends the pause at once for a sleep that fell into the attempt and
/// within a second of the wake for one during the pause. Needs a tokio runtime
/// with timers.
pub async fn rest(pause: Duration, since: Duration) -> bool {
    rest_by(pause, since, slept).await
}

/// [`rest`] on the clock `slept`.
async fn rest_by(pause: Duration, since: Duration, slept: impl Fn() -> Duration) -> bool {
    let mut left = pause;
    let mut seen = slept();
    if seen.saturating_sub(since) >= SLEEP {
        return true;
    }
    while !left.is_zero() {
        let step = left.min(STEP);
        tokio::time::sleep(step).await;
        left -= step;
        let now = slept();
        if now.saturating_sub(seen) >= SLEEP {
            return true;
        }
        seen = now;
    }
    false
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::time::Duration;

    use tokio::time::{Instant, sleep};

    use super::{rest_by, slept};

    /// A reading that stands still while the Machine is awake.
    #[test]
    fn a_machine_that_stays_awake_has_not_slept() {
        let before = slept();
        std::thread::yield_now();

        assert!(slept().abs_diff(before) < Duration::from_secs(1));
    }

    const PAUSE: Duration = Duration::from_secs(30);

    #[tokio::test(start_paused = true)]
    async fn a_rest_runs_in_full_while_the_two_clocks_only_drift() {
        let slept = Cell::new(Duration::ZERO);
        let started = Instant::now();
        let woke = rest_by(PAUSE, Duration::ZERO, || {
            slept.set(slept.get() + Duration::from_millis(3));
            slept.get()
        })
        .await;

        assert!(!woke);
        assert_eq!(started.elapsed(), PAUSE);
    }

    #[tokio::test(start_paused = true)]
    async fn a_wake_ends_a_rest_early() {
        let slept = Cell::new(Duration::ZERO);
        let started = Instant::now();
        let sleeping = async {
            sleep(Duration::from_millis(3_500)).await;
            slept.set(Duration::from_mins(2));
        };

        let (woke, ()) = tokio::join!(rest_by(PAUSE, Duration::ZERO, || slept.get()), sleeping);

        assert!(woke);
        assert_eq!(started.elapsed(), Duration::from_secs(4));
    }

    #[tokio::test(start_paused = true)]
    async fn a_sleep_during_the_attempt_before_ends_the_rest_at_once() {
        let started = Instant::now();

        let woke = rest_by(PAUSE, Duration::ZERO, || Duration::from_mins(2)).await;

        assert!(woke);
        assert_eq!(started.elapsed(), Duration::ZERO);
    }
}
