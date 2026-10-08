//! The wall-clock time and the power events the trigger engine reads,
//! behind a trait and a plain enum so tests can drive them.

use std::fmt;

use chrono::{DateTime, Utc};

/// Where the trigger engine reads the wall-clock time. Schedules are
/// checked against it, so it is the time a suspended machine wakes up to,
/// not a monotonic clock.
pub trait Clock: fmt::Debug + Send + Sync {
    /// The time now.
    fn now(&self) -> DateTime<Utc>;
}

/// The system's wall clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// Something the machine's power management did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEvent {
    /// The machine is about to suspend.
    Sleeping,
    /// The machine woke from suspend.
    Woke,
}

/// `time` in milliseconds since the Unix epoch; a time before it is 0.
pub(crate) fn to_millis(time: DateTime<Utc>) -> u64 {
    u64::try_from(time.timestamp_millis()).unwrap_or(0)
}

/// The time `millis` milliseconds after the Unix epoch, or `None` when it
/// isn't a time chrono can hold.
pub(crate) fn from_millis(millis: u64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp_millis(i64::try_from(millis).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_survives_the_trip_through_milliseconds() {
        let time = DateTime::from_timestamp_millis(1_790_000_000_123).unwrap();

        assert_eq!(from_millis(to_millis(time)), Some(time));
    }

    #[test]
    fn a_time_before_the_epoch_counts_as_the_epoch() {
        let before = DateTime::from_timestamp_millis(-5).unwrap();

        assert_eq!(to_millis(before), 0);
    }
}
