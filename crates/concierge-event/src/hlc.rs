//! The hybrid logical clock that stamps every event (ADR 0011).

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

/// Bits of an [`Hlc`] that hold the counter. The rest hold milliseconds.
const COUNTER_BITS: u32 = 16;
const COUNTER_MAX: u64 = (1 << COUNTER_BITS) - 1;
/// The largest wall-clock reading that still packs into an `i64`, which is
/// how SQLite stores it. It is about the year 6400.
const WALL_MAX: u64 = (i64::MAX as u64) >> COUNTER_BITS;

/// A hybrid logical clock reading: milliseconds since the Unix epoch plus a
/// counter that orders events written within the same millisecond.
///
/// Readings compare by time, then counter. A Machine's readings only ever
/// go up, even when its system clock goes backwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hlc(u64);

impl Hlc {
    /// The reading before every other.
    pub const ZERO: Self = Self(0);

    /// The reading at `wall_millis` with `counter`. Readings past the year
    /// 6400 are clamped.
    #[must_use]
    pub fn new(wall_millis: u64, counter: u16) -> Self {
        Self((wall_millis.min(WALL_MAX) << COUNTER_BITS) | u64::from(counter))
    }

    /// Milliseconds since the Unix epoch.
    #[must_use]
    pub const fn wall_millis(self) -> u64 {
        self.0 >> COUNTER_BITS
    }

    /// The counter within the millisecond.
    #[must_use]
    pub const fn counter(self) -> u16 {
        // The mask keeps 16 bits, so the cast loses nothing.
        (self.0 & COUNTER_MAX) as u16
    }

    /// The next reading on this Machine, taken when the system clock reads
    /// `now_millis`. It is later than `self` and no earlier than `now`.
    #[must_use]
    pub fn tick(self, now_millis: u64) -> Self {
        let now = Self::new(now_millis, 0);
        if now > self { now } else { self.successor() }
    }

    /// The reading after seeing `remote`, an event from another Machine,
    /// when the system clock reads `now_millis`. It is later than both
    /// `self` and `remote`, so what this Machine writes next sorts after
    /// the event it just saw.
    #[must_use]
    pub fn observe(self, remote: Self, now_millis: u64) -> Self {
        let now = Self::new(now_millis, 0);
        let latest = self.max(remote);
        if now > latest {
            now
        } else {
            latest.successor()
        }
    }

    /// The smallest reading after this one. A full counter rolls over into
    /// the next millisecond.
    fn successor(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    /// The reading as one signed 64-bit integer, which keeps its order:
    /// how a store or the wire packs it.
    #[must_use]
    pub fn to_packed(self) -> i64 {
        // `new` keeps the wall clock below `WALL_MAX`, so the top bit is
        // always clear.
        i64::try_from(self.0).unwrap_or(i64::MAX)
    }

    /// A reading from its packed form, or `None` if it is negative.
    pub fn from_packed(packed: i64) -> Option<Self> {
        u64::try_from(packed).ok().map(Self)
    }
}

/// `<millis>.<counter>`, which sorts the same way as the readings do only
/// when the widths match. It is for logs and tests, not for ordering.
impl fmt::Display for Hlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.wall_millis(), self.counter())
    }
}

/// Where the store reads the time from.
pub trait Clock: fmt::Debug {
    /// Milliseconds since the Unix epoch.
    fn now_millis(&self) -> u64;
}

/// The system clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_millis(&self) -> u64 {
        // A clock set before 1970 reads as the epoch; the HLC then keeps
        // counting up from the last reading.
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::Hlc;

    #[test]
    fn a_reading_keeps_its_time_and_counter() {
        let hlc = Hlc::new(1_700_000_000_000, 7);

        assert_eq!(hlc.wall_millis(), 1_700_000_000_000);
        assert_eq!(hlc.counter(), 7);
    }

    #[test]
    fn a_tick_follows_the_system_clock_when_it_moves_forward() {
        let hlc = Hlc::new(1_000, 3);

        assert_eq!(hlc.tick(2_000), Hlc::new(2_000, 0));
    }

    #[test]
    fn a_tick_in_the_same_millisecond_bumps_the_counter() {
        let hlc = Hlc::new(1_000, 3);

        assert_eq!(hlc.tick(1_000), Hlc::new(1_000, 4));
    }

    #[test]
    fn a_tick_never_goes_backwards_when_the_system_clock_does() {
        let hlc = Hlc::new(5_000, 0);

        let next = hlc.tick(1_000);

        assert!(next > hlc);
        assert_eq!(next, Hlc::new(5_000, 1));
    }

    #[test]
    fn a_full_counter_rolls_into_the_next_millisecond() {
        let hlc = Hlc::new(1_000, u16::MAX);

        assert_eq!(hlc.tick(1_000), Hlc::new(1_001, 0));
    }

    #[test]
    fn observing_a_reading_from_the_future_moves_past_it() {
        let local = Hlc::new(1_000, 0);
        let remote = Hlc::new(9_000, 4);

        let next = local.observe(remote, 2_000);

        assert!(next > remote);
        assert_eq!(next, Hlc::new(9_000, 5));
    }

    #[test]
    fn observing_an_old_reading_follows_the_system_clock() {
        let local = Hlc::new(1_000, 0);
        let remote = Hlc::new(500, 9);

        assert_eq!(local.observe(remote, 2_000), Hlc::new(2_000, 0));
    }

    #[test]
    fn a_reading_survives_its_packed_form() {
        let hlc = Hlc::new(1_700_000_000_000, 65_535);

        assert_eq!(Hlc::from_packed(hlc.to_packed()), Some(hlc));
        assert_eq!(Hlc::from_packed(-1), None);
    }

    #[test]
    fn a_reading_past_the_year_6400_is_clamped_so_it_still_packs() {
        let hlc = Hlc::new(u64::MAX, 1);

        assert!(hlc.to_packed() > 0);
        assert_eq!(Hlc::from_packed(hlc.to_packed()), Some(hlc));
    }
}
