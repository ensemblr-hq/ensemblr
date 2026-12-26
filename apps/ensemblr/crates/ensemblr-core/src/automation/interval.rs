//! The interval rule: when an automation is due (ADR 0250).
//! Pure: every time is passed in, as milliseconds since the Unix epoch.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Why a string isn't a [`Span`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SpanProblem {
    /// The text isn't an integer followed by `s`, `m` or `h`.
    #[error("a span is a whole number followed by s, m or h, such as 90s, 15m or 2h")]
    Grammar,
    /// The span is zero.
    #[error("a span is longer than zero")]
    Zero,
    /// The span is more seconds than fit in 64 bits.
    #[error("the span is too long")]
    Overflow,
    /// An `every` shorter than [`Span::MIN_EVERY`].
    #[error("an automation runs at most once a minute: every is at least 1m")]
    TooShort,
}

/// A length of time: a whole number of seconds, written as an integer and
/// `s`, `m` or `h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span(u64);

impl Span {
    /// The shortest `every`: one minute.
    pub const MIN_EVERY: Self = Self(60);

    /// The `timeout` an automation has unless it sets one: ten minutes.
    pub const DEFAULT_TIMEOUT: Self = Self(600);

    /// A span of `seconds`, or `None` for zero.
    #[must_use]
    pub const fn from_secs(seconds: u64) -> Option<Self> {
        if seconds == 0 {
            None
        } else {
            Some(Self(seconds))
        }
    }

    /// The span `text` spells.
    ///
    /// # Errors
    ///
    /// [`SpanProblem`] naming what is wrong with `text`.
    pub fn parse(text: &str) -> Result<Self, SpanProblem> {
        let unit = text.chars().next_back().ok_or(SpanProblem::Grammar)?;
        let factor: u64 = match unit {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            _ => return Err(SpanProblem::Grammar),
        };
        let digits = text.strip_suffix(unit).unwrap_or_default();
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(SpanProblem::Grammar);
        }
        let count: u64 = digits.parse().map_err(|_| SpanProblem::Overflow)?;
        let seconds = count.checked_mul(factor).ok_or(SpanProblem::Overflow)?;
        Self::from_secs(seconds).ok_or(SpanProblem::Zero)
    }

    /// The span `text` spells, which must also be at least
    /// [`Span::MIN_EVERY`]: the grammar of an automation's `every`.
    ///
    /// # Errors
    ///
    /// [`SpanProblem::TooShort`] under a minute, else as [`Span::parse`].
    pub fn parse_every(text: &str) -> Result<Self, SpanProblem> {
        let span = Self::parse(text)?;
        if span < Self::MIN_EVERY {
            return Err(SpanProblem::TooShort);
        }
        Ok(span)
    }

    /// The span in seconds.
    #[must_use]
    pub const fn as_secs(self) -> u64 {
        self.0
    }

    /// The span in milliseconds, saturating at `i64::MAX`.
    #[must_use]
    pub fn as_millis(self) -> i64 {
        i64::try_from(self.0)
            .ok()
            .and_then(|seconds| seconds.checked_mul(1000))
            .unwrap_or(i64::MAX)
    }
}

impl fmt::Display for Span {
    /// The canonical form: the largest unit that divides the span evenly.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let seconds = self.0;
        if seconds.is_multiple_of(3600) {
            write!(formatter, "{}h", seconds / 3600)
        } else if seconds.is_multiple_of(60) {
            write!(formatter, "{}m", seconds / 60)
        } else {
            write!(formatter, "{seconds}s")
        }
    }
}

impl Serialize for Span {
    /// Writes the span in its canonical form (`90s`, `15m`, `2h`).
    ///
    /// # Errors
    ///
    /// Whatever `serializer` fails with.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Span {
    /// Reads a string and parses it as a span.
    ///
    /// # Errors
    ///
    /// The deserializer's, or the span's own problem as a custom error.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

/// Why an automation fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cause {
    /// Its interval elapsed.
    Interval,
    /// Two or more whole intervals passed, the app having been closed or
    /// asleep: it fires once, however many ticks it missed.
    CatchUp,
    /// The user pressed Run now.
    RunNow,
}

/// A look that is less than this short of a tick counts as on it.
///
/// The engine looks at a fixed pace and reads the wall clock, so a look can
/// land a few milliseconds before the tick it is there for. Held to the full
/// interval, that tick would wait for the next look: a `1m` automation would
/// run at 90 s.
const EARLY_LOOK_MS: i128 = 1000;

/// What [`decide`] says about one automation at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Less than `every` has passed since the last firing; it is due at
    /// `due_at_ms`.
    NotDue {
        /// When it falls due, in milliseconds since the Unix epoch.
        due_at_ms: i64,
    },
    /// Fire it now.
    Due {
        /// Why it fires.
        cause: Cause,
    },
    /// It is due, but one of the Project's runs is still queued or running.
    /// The caller logs the skip and moves the last-fired time to now, so a
    /// skipped tick is consumed, not retried at once.
    Skipped,
    /// The clock is before the last-fired time. Nothing fires; the caller
    /// moves the last-fired time back to now.
    ClockBack,
}

/// Whether an automation is due.
///
/// `since_ms` is when it last fired, or when it was enabled if it never
/// has. `project_busy` is true while one of the Project's automation runs
/// is queued or running. Checked in order: clock back, not due, busy, due.
/// A look less than one second short of a tick counts as on it, for the
/// first tick and for the second, which makes the run a catch-up.
#[must_use]
pub fn decide(every: Span, since_ms: i64, now_ms: i64, project_busy: bool) -> Decision {
    if now_ms < since_ms {
        return Decision::ClockBack;
    }
    let every_ms = i128::from(every.0) * 1000;
    let elapsed = i128::from(now_ms) - i128::from(since_ms);
    let reached = elapsed + EARLY_LOOK_MS - 1;
    if reached < every_ms {
        return Decision::NotDue {
            due_at_ms: i64::try_from(i128::from(since_ms) + every_ms).unwrap_or(i64::MAX),
        };
    }
    if project_busy {
        return Decision::Skipped;
    }
    let cause = if reached >= every_ms * 2 {
        Cause::CatchUp
    } else {
        Cause::Interval
    };
    Decision::Due { cause }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY: Span = Span(900);
    const EVERY_MS: i64 = 900_000;

    #[test]
    fn a_single_saturated_interval_is_not_a_catch_up() {
        let every = Span::parse("5000000000000000s").unwrap();
        assert_eq!(
            decide(every, 0, i64::MAX, false),
            Decision::Due {
                cause: Cause::Interval
            }
        );
    }

    #[test]
    fn valid_spans_parse_and_display_canonically() {
        for (text, seconds, shown) in [
            ("90s", 90, "90s"),
            ("15m", 900, "15m"),
            ("2h", 7200, "2h"),
            ("60m", 3600, "1h"),
            ("120s", 120, "2m"),
            ("007s", 7, "7s"),
        ] {
            let span = Span::parse(text).unwrap();
            assert_eq!(span.as_secs(), seconds, "{text}");
            assert_eq!(span.to_string(), shown, "{text}");
            assert_eq!(Span::parse(&span.to_string()), Ok(span));
        }
    }

    #[test]
    fn bad_spans_are_refused() {
        for text in [
            "-5m", "+5m", "5", "5d", "1.5h", " 5m", "5m ", "5 m", "", "m", "h5",
        ] {
            assert_eq!(Span::parse(text), Err(SpanProblem::Grammar), "{text:?}");
        }
        for text in ["0m", "0s", "000h"] {
            assert_eq!(Span::parse(text), Err(SpanProblem::Zero), "{text:?}");
        }
        for text in ["18446744073709551616s", "18446744073709551615h"] {
            assert_eq!(Span::parse(text), Err(SpanProblem::Overflow), "{text:?}");
        }
    }

    #[test]
    fn an_every_under_a_minute_has_its_own_problem() {
        assert_eq!(Span::parse_every("59s"), Err(SpanProblem::TooShort));
        assert_eq!(Span::parse_every("60s"), Ok(Span::MIN_EVERY));
        assert_eq!(Span::parse_every("1m"), Ok(Span::MIN_EVERY));
        assert_eq!(Span::parse_every("0m"), Err(SpanProblem::Zero));
        assert_eq!(Span::DEFAULT_TIMEOUT.to_string(), "10m");
    }

    #[test]
    fn a_span_is_a_string_in_json() {
        let span: Span = serde_json::from_str("\"15m\"").unwrap();
        assert_eq!(span, EVERY);
        assert_eq!(serde_json::to_string(&span).unwrap(), "\"15m\"");
        assert!(serde_json::from_str::<Span>("\"0m\"").is_err());
    }

    #[test]
    fn a_cause_is_written_in_kebab_case() {
        assert_eq!(
            serde_json::to_string(&Cause::CatchUp).unwrap(),
            "\"catch-up\""
        );
        assert_eq!(
            serde_json::to_string(&Cause::RunNow).unwrap(),
            "\"run-now\""
        );
        assert_eq!(
            serde_json::to_string(&Cause::Interval).unwrap(),
            "\"interval\""
        );
    }

    #[test]
    fn it_is_due_exactly_at_every() {
        assert_eq!(
            decide(EVERY, 1000, 1000 + EVERY_MS, false),
            Decision::Due {
                cause: Cause::Interval
            }
        );
    }

    #[test]
    fn a_look_less_than_a_second_short_is_due() {
        for short in [1, 3, 999] {
            assert_eq!(
                decide(EVERY, 1000, 1000 + EVERY_MS - short, false),
                Decision::Due {
                    cause: Cause::Interval
                },
                "{short}"
            );
        }
    }

    #[test]
    fn it_is_not_due_a_whole_second_before() {
        assert_eq!(
            decide(EVERY, 1000, 1000 + EVERY_MS - 1000, false),
            Decision::NotDue {
                due_at_ms: 1000 + EVERY_MS
            }
        );
    }

    #[test]
    fn a_catch_up_starts_less_than_a_second_short_of_two_intervals() {
        assert_eq!(
            decide(EVERY, 0, 2 * EVERY_MS - 999, false),
            Decision::Due {
                cause: Cause::CatchUp
            }
        );
        assert_eq!(
            decide(EVERY, 0, 2 * EVERY_MS - 1000, false),
            Decision::Due {
                cause: Cause::Interval
            }
        );
    }

    #[test]
    fn a_clock_set_back_fires_nothing() {
        assert_eq!(decide(EVERY, 5000, 4999, false), Decision::ClockBack);
        assert_eq!(decide(EVERY, 5000, 4999, true), Decision::ClockBack);
    }

    #[test]
    fn a_due_tick_is_skipped_while_the_project_is_busy() {
        assert_eq!(decide(EVERY, 0, EVERY_MS, true), Decision::Skipped);
        assert_eq!(decide(EVERY, 0, 10 * EVERY_MS, true), Decision::Skipped);
    }

    #[test]
    fn busy_does_not_matter_when_not_due() {
        assert_eq!(
            decide(EVERY, 0, EVERY_MS - 1000, true),
            Decision::NotDue {
                due_at_ms: EVERY_MS
            }
        );
    }

    #[test]
    fn extreme_times_do_not_overflow() {
        assert_eq!(
            decide(EVERY, i64::MAX - 1, i64::MAX, false),
            Decision::NotDue {
                due_at_ms: i64::MAX
            }
        );
        assert_eq!(
            decide(EVERY, i64::MIN, i64::MAX, false),
            Decision::Due {
                cause: Cause::CatchUp
            }
        );
    }
}
