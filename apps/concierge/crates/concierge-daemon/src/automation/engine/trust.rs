//! Whether the wall clock can be trusted with the schedules (ADR 0021).
//!
//! The engine keeps the latest time the clock has shown, to the hour, in
//! meta under `clock-seen`. A clock more than [`UNSYNCED`] below it is
//! taken for an unsynced one (a dead battery's reset, a boot before NTP):
//! schedules wait for it. The latest time seen can itself be wrong, after
//! a one-off jump forward, so it gives way: to a save of any Automation,
//! and to a clock that has stayed below it for [`GIVE_WAY`] of the
//! engine's own monotonic time, which an unsynced clock rarely does.

use chrono::{DateTime, TimeDelta, Utc};
use tokio::time::{Duration, Instant};

/// The store meta key that holds the latest wall-clock time the engine has
/// seen, to a granularity of [`SEEN_STEP`].
pub(crate) const CLOCK_KEY: &str = "clock-seen";
/// How far below the latest time seen the wall clock may be before it is an
/// unsynced clock rather than a clock someone corrected.
const UNSYNCED: TimeDelta = TimeDelta::days(1);
/// How much later than the one stored a time seen has to be to be stored.
const SEEN_STEP: TimeDelta = TimeDelta::hours(1);
/// How long the clock has to stay below the latest time seen, by the
/// engine's monotonic clock, before that time is taken for the wrong one.
pub(super) const GIVE_WAY: Duration = Duration::from_hours(1);

/// What the engine knows about the wall clock.
#[derive(Debug, Default)]
pub(super) struct Trust {
    /// The latest time the wall clock has shown, to the hour.
    seen: Option<DateTime<Utc>>,
    /// Since when, by the monotonic clock, the wall clock has been far
    /// below `seen`.
    unsynced_since: Option<Instant>,
}

/// What came of looking at the wall clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Look {
    /// Whether schedules may follow the clock.
    pub(super) trusted: bool,
    /// Whether that changed with this look.
    pub(super) changed: bool,
    /// A new latest time seen, for the store.
    pub(super) store: Option<DateTime<Utc>>,
}

impl Trust {
    /// Trust that starts from the latest time seen the store holds.
    pub(super) const fn new(seen: Option<DateTime<Utc>>) -> Self {
        Self {
            seen,
            unsynced_since: None,
        }
    }

    /// Takes in a reload of the Automations, with `seen` as the store now has
    /// it. A save (`saved`) makes now the latest time seen (ADR 0021), so
    /// trust starts over from it. Any other reload, such as for another
    /// Machine's change, keeps the wait that has run.
    pub(super) fn reloaded(&mut self, saved: bool, seen: Option<DateTime<Utc>>) {
        if saved {
            *self = Self::new(seen);
        }
    }

    /// Whether the clock was far below the latest time seen at the last look.
    pub(super) const fn is_unsynced(&self) -> bool {
        self.unsynced_since.is_some()
    }

    /// The latest time seen, for the log.
    pub(super) const fn seen(&self) -> Option<DateTime<Utc>> {
        self.seen
    }

    /// Looks at the wall clock showing `now` when the monotonic clock shows
    /// `at`.
    pub(super) fn look(&mut self, now: DateTime<Utc>, at: Instant) -> Look {
        let was_unsynced = self.is_unsynced();
        let below = self.seen.is_some_and(|seen| now < seen - UNSYNCED);
        if below {
            let since = *self.unsynced_since.get_or_insert(at);
            if at.duration_since(since) < GIVE_WAY {
                return Look {
                    trusted: false,
                    changed: !was_unsynced,
                    store: None,
                };
            }
            // Below for that long, it is the latest time seen that was wrong.
            self.seen = None;
        }
        self.unsynced_since = None;
        let store = self
            .seen
            .is_none_or(|seen| now - seen >= SEEN_STEP)
            .then_some(now);
        if store.is_some() {
            self.seen = store;
        }
        Look {
            trusted: true,
            changed: was_unsynced,
            store,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text).unwrap().to_utc()
    }

    #[test]
    fn a_reload_that_is_not_a_save_keeps_the_wait_for_the_clock() {
        let start = Instant::now();
        let seen = Some(at("2026-01-05T08:00:00Z"));
        let behind = at("2026-01-01T08:00:00Z");
        let mut trust = Trust::new(seen);
        assert!(!trust.look(behind, start).trusted);

        trust.reloaded(false, seen);

        assert!(trust.look(behind, start + GIVE_WAY).trusted);
    }

    #[test]
    fn a_clock_a_day_below_the_latest_time_seen_is_unsynced() {
        let start = Instant::now();
        let seen = Some(at("2026-01-05T08:00:00Z"));

        assert!(
            Trust::new(None)
                .look(at("1970-01-01T00:00:00Z"), start)
                .trusted
        );
        assert!(
            Trust::new(seen)
                .look(at("2026-01-05T07:00:00Z"), start)
                .trusted
        );
        assert!(
            Trust::new(seen)
                .look(at("2026-01-04T08:00:00Z"), start)
                .trusted
        );
        assert!(
            !Trust::new(seen)
                .look(at("2026-01-04T07:59:59Z"), start)
                .trusted
        );
        assert!(
            !Trust::new(seen)
                .look(at("1970-01-01T00:00:10Z"), start)
                .trusted
        );
    }

    #[test]
    fn a_clock_that_comes_right_is_trusted_again() {
        let start = Instant::now();
        let mut trust = Trust::new(Some(at("2026-01-05T08:00:00Z")));

        let behind = trust.look(at("1970-01-01T00:00:10Z"), start);
        let right = trust.look(at("2026-01-05T08:30:00Z"), start + GIVE_WAY / 2);

        assert_eq!((behind.trusted, behind.changed), (false, true));
        assert_eq!((right.trusted, right.changed), (true, true));
        assert_eq!(right.store, None, "less than an hour after the time seen");
    }

    #[test]
    fn a_latest_time_seen_the_clock_stays_below_for_an_hour_gives_way() {
        let start = Instant::now();
        // A one-off jump forward left the latest time seen in 2030.
        let mut trust = Trust::new(Some(at("2030-01-01T00:00:00Z")));
        let now = at("2026-01-05T08:00:00Z");

        let first = trust.look(now, start);
        let still = trust.look(now, start + GIVE_WAY - Duration::from_secs(1));
        let given_way = trust.look(now, start + GIVE_WAY);

        assert!(!first.trusted && first.changed);
        assert!(!still.trusted && !still.changed);
        assert_eq!(
            given_way,
            Look {
                trusted: true,
                changed: true,
                store: Some(now),
            }
        );
        assert_eq!(trust.seen(), Some(now));
        assert!(!trust.is_unsynced());
    }

    #[test]
    fn the_time_seen_moves_forward_an_hour_at_a_time() {
        let start = Instant::now();
        let mut trust = Trust::new(None);

        let first = trust.look(at("2026-01-05T08:00:00Z"), start);
        let soon = trust.look(at("2026-01-05T08:59:00Z"), start);
        let later = trust.look(at("2026-01-05T09:00:00Z"), start);

        assert_eq!(first.store, Some(at("2026-01-05T08:00:00Z")));
        assert_eq!(soon.store, None);
        assert_eq!(later.store, Some(at("2026-01-05T09:00:00Z")));
    }
}
