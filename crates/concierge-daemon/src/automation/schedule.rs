//! When a schedule fires (ADR 0021).
//!
//! Every schedule has a checkpoint: the time it was last checked. A
//! schedule is due when its cron expression has matched since then. All the
//! matches a stopped daemon or a suspended machine missed collapse into one
//! Run, however old they are, and the checkpoint moves to now. A clock that
//! went back moves the checkpoint back with it and fires nothing.
//!
//! Cron expressions are read in local time. croner walks the wall clock,
//! so a time the clock skips or repeats at a daylight-saving change still
//! matches once.

use chrono::{DateTime, TimeZone, Utc};
use concierge_core::{ParsedSchedule, Schedule};

/// What a schedule should do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Nothing has matched since the checkpoint.
    Wait,
    /// At least one match passed: start one Run and move the checkpoint to
    /// now.
    Fire,
    /// The clock is behind the checkpoint: move the checkpoint to now and
    /// start nothing.
    Rewind,
}

/// Reads `expression` as a five-field cron expression, such as
/// `0 9 * * MON`. The editors read it the same way as it is typed.
pub(crate) fn parse_cron(expression: &str) -> Result<ParsedSchedule, String> {
    Schedule::new(expression)
        .parse()
        .map_err(|error| error.to_string())
}

/// The first time after `after` that `cron` matches in `zone`, or `None`
/// when it never matches again.
pub(crate) fn next_after<Tz: TimeZone>(
    cron: &ParsedSchedule,
    after: DateTime<Utc>,
    zone: &Tz,
) -> Option<DateTime<Utc>> {
    cron.next_after(after, zone)
}

/// What a schedule last checked at `checked` should do at `now`.
pub(crate) fn evaluate<Tz: TimeZone>(
    cron: &ParsedSchedule,
    checked: DateTime<Utc>,
    now: DateTime<Utc>,
    zone: &Tz,
) -> Step {
    if now < checked {
        return Step::Rewind;
    }
    match next_after(cron, checked, zone) {
        Some(due) if due <= now => Step::Fire,
        _ => Step::Wait,
    }
}

#[cfg(test)]
mod tests {
    use chrono::{
        Duration, FixedOffset, LocalResult, NaiveDate, NaiveDateTime, Offset as _, TimeZone,
    };

    use super::*;

    /// Central European time in 2026: UTC+1, and UTC+2 from 29 March 01:00
    /// UTC to 25 October 01:00 UTC. chrono-tz isn't a dependency, so the
    /// tests carry the one zone they need.
    #[derive(Debug, Clone, Copy)]
    struct Zurich;

    fn winter() -> FixedOffset {
        FixedOffset::east_opt(3600).unwrap()
    }

    fn summer() -> FixedOffset {
        FixedOffset::east_opt(7200).unwrap()
    }

    fn utc(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text).unwrap().to_utc()
    }

    impl TimeZone for Zurich {
        type Offset = FixedOffset;

        fn from_offset(_offset: &FixedOffset) -> Self {
            Self
        }

        fn offset_from_local_date(&self, local: &NaiveDate) -> LocalResult<FixedOffset> {
            self.offset_from_local_datetime(&local.and_hms_opt(12, 0, 0).unwrap())
        }

        fn offset_from_local_datetime(&self, local: &NaiveDateTime) -> LocalResult<FixedOffset> {
            let fits = |offset: FixedOffset| {
                let instant = *local - Duration::seconds(offset.local_minus_utc().into());
                self.offset_from_utc_datetime(&instant) == offset
            };
            match (fits(summer()), fits(winter())) {
                (true, true) => LocalResult::Ambiguous(summer(), winter()),
                (true, false) => LocalResult::Single(summer()),
                (false, true) => LocalResult::Single(winter()),
                (false, false) => LocalResult::None,
            }
        }

        fn offset_from_utc_date(&self, utc: &NaiveDate) -> FixedOffset {
            self.offset_from_utc_datetime(&utc.and_hms_opt(0, 0, 0).unwrap())
        }

        fn offset_from_utc_datetime(&self, instant: &NaiveDateTime) -> FixedOffset {
            let starts = utc("2026-03-29T01:00:00Z").naive_utc();
            let ends = utc("2026-10-25T01:00:00Z").naive_utc();
            if (starts..ends).contains(instant) {
                summer()
            } else {
                winter()
            }
        }
    }

    /// Every match of `cron` in Zurich after `from` up to `to`.
    fn matches(cron: &str, from: &str, to: &str) -> Vec<DateTime<Utc>> {
        let cron = parse_cron(cron).unwrap();
        let to = utc(to);
        let mut found = Vec::new();
        let mut after = utc(from);
        while let Some(next) = next_after(&cron, after, &Zurich).filter(|next| *next <= to) {
            found.push(next);
            after = next;
        }
        found
    }

    #[test]
    fn the_test_zone_skips_and_repeats_an_hour() {
        assert_eq!(
            Zurich
                .offset_from_utc_datetime(&utc("2026-07-01T00:00:00Z").naive_utc())
                .fix(),
            summer()
        );
        let skipped = NaiveDate::from_ymd_opt(2026, 3, 29)
            .unwrap()
            .and_hms_opt(2, 30, 0)
            .unwrap();
        let repeated = NaiveDate::from_ymd_opt(2026, 10, 25)
            .unwrap()
            .and_hms_opt(2, 30, 0)
            .unwrap();

        assert_eq!(Zurich.from_local_datetime(&skipped), LocalResult::None);
        assert!(matches!(
            Zurich.from_local_datetime(&repeated),
            LocalResult::Ambiguous(_, _)
        ));
    }

    #[test]
    fn a_five_field_cron_expression_with_a_day_name_parses() {
        assert!(parse_cron("0 9 * * MON").is_ok());
        assert!(parse_cron("*/15 * * * *").is_ok());
    }

    #[test]
    fn something_that_is_not_a_cron_expression_is_refused() {
        for expression in ["", "every day", "61 * * * *", "0 9 * *"] {
            assert!(parse_cron(expression).is_err(), "{expression:?}");
        }
    }

    #[test]
    fn a_schedule_waits_until_its_next_match() {
        let cron = parse_cron("0 9 * * *").unwrap();
        let checked = utc("2026-01-05T07:00:00Z");

        assert_eq!(
            evaluate(&cron, checked, utc("2026-01-05T07:59:59Z"), &Zurich),
            Step::Wait
        );
        assert_eq!(
            evaluate(&cron, checked, utc("2026-01-05T08:00:00Z"), &Zurich),
            Step::Fire
        );
    }

    #[test]
    fn many_missed_matches_fire_once() {
        let cron = parse_cron("*/5 * * * *").unwrap();

        // A week asleep is still one Run.
        let step = evaluate(
            &cron,
            utc("2026-01-05T07:00:00Z"),
            utc("2026-01-12T07:00:00Z"),
            &Zurich,
        );

        assert_eq!(step, Step::Fire);
    }

    #[test]
    fn a_clock_that_went_back_rewinds_without_firing() {
        let cron = parse_cron("* * * * *").unwrap();

        let step = evaluate(
            &cron,
            utc("2026-01-05T07:00:00Z"),
            utc("2026-01-05T06:00:00Z"),
            &Zurich,
        );

        assert_eq!(step, Step::Rewind);
    }

    #[test]
    fn a_time_the_clock_skips_still_fires_once_that_night() {
        let fired = matches("30 2 * * *", "2026-03-28T00:00:00Z", "2026-03-30T12:00:00Z");

        // 28 and 30 March at 02:30, and 29 March once, whenever croner
        // puts the skipped 02:30.
        assert_eq!(fired.len(), 3, "{fired:?}");
        assert_eq!(fired[0], utc("2026-03-28T01:30:00Z"));
        assert!(
            fired[1] > utc("2026-03-29T00:00:00Z") && fired[1] < utc("2026-03-29T02:00:00Z"),
            "{fired:?}"
        );
        assert_eq!(fired[2], utc("2026-03-30T00:30:00Z"));
    }

    #[test]
    fn a_time_the_clock_repeats_fires_once() {
        let fired = matches("30 2 * * *", "2026-10-24T12:00:00Z", "2026-10-25T12:00:00Z");

        assert_eq!(fired.len(), 1, "{fired:?}");
    }

    #[test]
    fn an_hourly_schedule_keeps_firing_every_real_hour_across_the_repeated_hour() {
        let fired = matches("0 * * * *", "2026-10-24T22:30:00Z", "2026-10-25T03:30:00Z");

        // Five real hours pass, and the wall clock shows 02:00 twice.
        assert_eq!(fired.len(), 5, "{fired:?}");
        assert!(fired.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
