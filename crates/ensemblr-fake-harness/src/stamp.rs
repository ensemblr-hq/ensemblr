//! Latency stamps: ` [[t:N]]` appended to streamed text, `N` the time the
//! fake scheduled that delta for, in nanoseconds of `CLOCK_MONOTONIC`.
//! That clock is the same in every process of the machine, so a client
//! that reads the stamp subtracts it from [`monotonic_nanos`] to get how
//! long the delta took to reach it. Made-up words never hold `[[`.

use std::fmt::Write as _;

/// What opens a stamp.
const OPEN: &str = "[[t:";
/// What closes it.
const CLOSE: &str = "]]";

/// Now on `CLOCK_MONOTONIC`, in nanoseconds.
#[must_use]
pub fn monotonic_nanos() -> u64 {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    let seconds = u64::try_from(now.tv_sec).unwrap_or_default();
    let nanos = u64::try_from(now.tv_nsec).unwrap_or_default();
    seconds.saturating_mul(1_000_000_000).saturating_add(nanos)
}

/// Appends the stamp ` [[t:nanos]]` to `text`.
pub fn push_stamp(text: &mut String, nanos: u64) {
    // Writing into a String can't fail.
    let _infallible = write!(text, " {OPEN}{nanos}{CLOSE}");
}

/// Every stamp in `text`, in order.
pub fn stamps(text: &str) -> impl Iterator<Item = u64> + '_ {
    text.match_indices(OPEN).filter_map(|(at, _)| {
        let rest = text.get(at + OPEN.len()..)?;
        let (digits, _) = rest.split_once(CLOSE)?;
        digits.parse().ok()
    })
}

#[cfg(test)]
mod tests {
    use super::{monotonic_nanos, push_stamp, stamps};

    #[test]
    fn stamps_read_back_in_order() {
        let mut text = "the parser".to_owned();
        push_stamp(&mut text, 17);
        text.push_str(" reads");
        push_stamp(&mut text, 18_000_000_000);

        assert_eq!(text, "the parser [[t:17]] reads [[t:18000000000]]");
        assert_eq!(stamps(&text).collect::<Vec<_>>(), [17, 18_000_000_000]);
    }

    #[test]
    fn text_that_only_looks_like_a_stamp_holds_none() {
        assert_eq!(stamps("[[t:]] [[t:12 [[t:x]]").count(), 0);
    }

    #[test]
    fn the_clock_moves_forward() {
        let before = monotonic_nanos();
        assert!(monotonic_nanos() >= before);
        assert!(before > 0);
    }
}
