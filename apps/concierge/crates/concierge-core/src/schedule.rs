//! Reading a [`Schedule`]: whether its cron expression is one, what shape it
//! has for a client to put in words, and when it next matches (ADR 0021,
//! 0044).
//!
//! The daemon fires a schedule with [`ParsedSchedule::next_after`], and both
//! UIs read the same expression with [`Schedule::parse`] while the user
//! types it, so the editor refuses exactly what the daemon would. Nothing
//! here reads the clock or the time zone: callers pass both in.

use std::error::Error;
use std::fmt;

use chrono::{DateTime, NaiveTime, TimeZone, Utc};
use croner::Cron;
use croner::parser::{CronParser, Seconds, Year};

use crate::Schedule;

/// The fields of a cron expression, in order.
const FIELDS: usize = 5;

/// The weekdays as a cron expression numbers them, Sunday first.
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// The months, January first.
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Monday to Friday, by their cron numbers.
const WORKING_DAYS: [u8; 5] = [1, 2, 3, 4, 5];

impl Schedule {
    /// Reads the cron expression.
    ///
    /// # Errors
    ///
    /// [`InvalidSchedule`] when it is blank or not a cron expression.
    pub fn parse(&self) -> Result<ParsedSchedule, InvalidSchedule> {
        let expression = self.cron().trim();
        if expression.is_empty() {
            return Err(InvalidSchedule::Blank);
        }
        // ADR 0021: five fields. croner's default also takes seconds and a
        // year, which would let `* * * * * *` fire every second.
        let parser = CronParser::builder()
            .seconds(Seconds::Disallowed)
            .year(Year::Disallowed)
            .build();
        match parser.parse(expression) {
            Ok(cron) => Ok(ParsedSchedule {
                cron,
                expression: expression.to_owned(),
            }),
            Err(error) => {
                let fields = expression.split_whitespace().count();
                if fields == FIELDS || expression.starts_with('@') {
                    Err(InvalidSchedule::Unreadable(error.to_string()))
                } else {
                    Err(InvalidSchedule::FieldCount(fields))
                }
            }
        }
    }
}

/// Why a [`Schedule`] can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidSchedule {
    /// Nothing is written.
    Blank,
    /// It has this many fields, not five.
    FieldCount(usize),
    /// It has five fields, and the parser refused them for this reason.
    Unreadable(String),
}

impl fmt::Display for InvalidSchedule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blank => f.write_str("it is blank"),
            Self::FieldCount(fields) => write!(
                f,
                "it has {fields} parts, not the five of minute, hour, day of the month, month \
                 and weekday"
            ),
            Self::Unreadable(reason) => f.write_str(reason),
        }
    }
}

impl Error for InvalidSchedule {}

/// A [`Schedule`] that was read.
#[derive(Debug, Clone)]
pub struct ParsedSchedule {
    cron: Cron,
    /// The expression, trimmed.
    expression: String,
}

impl ParsedSchedule {
    /// The first time after `after` that the schedule matches on the wall
    /// clock of `zone`, or `None` when it never matches again. A time a
    /// daylight-saving change skips or repeats still matches once.
    #[must_use]
    pub fn next_after<Tz: TimeZone>(
        &self,
        after: DateTime<Utc>,
        zone: &Tz,
    ) -> Option<DateTime<Utc>> {
        self.cron
            .find_next_occurrence(&after.with_timezone(zone), false)
            .ok()
            .map(|next| next.with_timezone(&Utc))
    }

    /// What the schedule says, for a client to put in words, or `None` for
    /// a shape without a sentence of its own.
    #[must_use]
    pub fn shape(&self) -> Option<ScheduleShape> {
        let expression = nickname(&self.expression).unwrap_or(&self.expression);
        let fields: Vec<&str> = expression.split_whitespace().collect();
        match fields.as_slice() {
            [minute, hour, day, month, weekday] => shape_of(minute, hour, day, month, weekday),
            _ => None,
        }
    }

    /// The cron expression as written, trimmed.
    #[must_use]
    pub fn expression(&self) -> &str {
        &self.expression
    }
}

/// What a schedule says, for a client to put in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleShape {
    /// Every `step` minutes, all day; 1 is every minute.
    Minutes {
        /// Minutes between runs.
        step: u8,
    },
    /// Every `step` hours at `minute`; 1 is every hour.
    Hours {
        /// Hours between runs.
        step: u8,
        /// The minute past the hour.
        minute: u8,
    },
    /// On `days`, at each of `times`, earliest first.
    Times {
        /// The days it runs on.
        days: ScheduleDays,
        /// The times of day, earliest first.
        times: Vec<NaiveTime>,
    },
}

/// The days a schedule with fixed times runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleDays {
    /// Every day.
    Every,
    /// Monday to Friday.
    WorkingDays,
    /// These, by their cron numbers (Sunday 0), in a week's order from
    /// Monday.
    Weekdays(Vec<u8>),
    /// This day of every month.
    Monthly(u8),
    /// This day of this month (January is 1), every year.
    Yearly {
        /// The day of the month.
        day: u8,
        /// The month, January as 1.
        month: u8,
    },
}

/// The five fields a nickname such as `@daily` stands for.
fn nickname(expression: &str) -> Option<&'static str> {
    Some(match expression.to_ascii_lowercase().as_str() {
        "@yearly" | "@annually" => "0 0 1 1 *",
        "@monthly" => "0 0 1 * *",
        "@weekly" => "0 0 * * SUN",
        "@daily" | "@midnight" => "0 0 * * *",
        "@hourly" => "0 * * * *",
        _ => return None,
    })
}

/// The common shapes, or `None` for a line with no sentence of its own.
fn shape_of(
    minute: &str,
    hour: &str,
    day: &str,
    month: &str,
    weekday: &str,
) -> Option<ScheduleShape> {
    let days = ScheduleDays::read(day, month, weekday)?;
    if let Some(step) = step(minute) {
        return (hour == "*" && days == ScheduleDays::Every && 60 % step == 0)
            .then_some(ScheduleShape::Minutes { step });
    }
    if minute == "*" {
        return (hour == "*" && days == ScheduleDays::Every)
            .then_some(ScheduleShape::Minutes { step: 1 });
    }
    let minute = number(minute, 0, 59)?;
    if hour == "*" {
        return (days == ScheduleDays::Every).then_some(ScheduleShape::Hours { step: 1, minute });
    }
    if let Some(step) = step(hour) {
        return (days == ScheduleDays::Every && 24 % step == 0 && step > 1)
            .then_some(ScheduleShape::Hours { step, minute });
    }
    let times = list(hour, 0, 23)?
        .into_iter()
        .filter_map(|hour| NaiveTime::from_hms_opt(hour.into(), minute.into(), 0))
        .collect();
    Some(ScheduleShape::Times { days, times })
}

impl ScheduleDays {
    /// The days the day, month and weekday fields name, or `None` when they
    /// name a combination with no sentence.
    fn read(day: &str, month: &str, weekday: &str) -> Option<Self> {
        let any = |field: &str| field == "*" || field == "?";
        match (any(day), any(month), any(weekday)) {
            (true, true, true) => Some(Self::Every),
            (true, true, false) => {
                let mut days = weekdays(weekday)?;
                if days.len() == WEEKDAYS.len() {
                    return Some(Self::Every);
                }
                days.sort_by_key(|day| (day + 6) % 7);
                Some(if days.as_slice() == WORKING_DAYS {
                    Self::WorkingDays
                } else {
                    Self::Weekdays(days)
                })
            }
            (false, true, true) => Some(Self::Monthly(number(day, 1, 31)?)),
            (false, false, true) => Some(Self::Yearly {
                day: number(day, 1, 31)?,
                month: month_number(month)?,
            }),
            _ => None,
        }
    }
}

/// The step of `*/n`, which runs every `n`.
fn step(field: &str) -> Option<u8> {
    field
        .strip_prefix("*/")
        .and_then(|step| step.parse().ok())
        .filter(|step| *step > 0)
}

/// `field` as one number from `min` to `max`.
fn number(field: &str, min: u8, max: u8) -> Option<u8> {
    field
        .parse()
        .ok()
        .filter(|value| (min..=max).contains(value))
}

/// `field` as numbers from `min` to `max`, listed with commas or as one
/// range, smallest first and each once.
fn list(field: &str, min: u8, max: u8) -> Option<Vec<u8>> {
    let mut values = Vec::new();
    for part in field.split(',') {
        if let Some((from, to)) = part.split_once('-') {
            let (from, to) = (number(from, min, max)?, number(to, min, max)?);
            if from > to {
                return None;
            }
            values.extend(from..=to);
        } else {
            values.push(number(part, min, max)?);
        }
    }
    values.sort_unstable();
    values.dedup();
    Some(values)
}

/// The weekdays a weekday field names, Sunday as 0 whether it was written
/// as 0, 7 or SUN.
fn weekdays(field: &str) -> Option<Vec<u8>> {
    let numbered: Vec<String> = field
        .split(',')
        .map(|part| {
            part.split('-')
                .map(|day| weekday_number(day).map(|day| day.to_string()))
                .collect::<Option<Vec<_>>>()
                .map(|days| days.join("-"))
        })
        .collect::<Option<_>>()?;
    let mut days: Vec<u8> = list(&numbered.join(","), 0, 7)?
        .into_iter()
        .map(|day| day % 7)
        .collect();
    days.sort_unstable();
    days.dedup();
    Some(days)
}

/// A weekday as its cron number, from a number or a three-letter name.
fn weekday_number(day: &str) -> Option<u8> {
    if let Ok(number) = day.parse::<u8>() {
        return (number <= 7).then_some(number);
    }
    WEEKDAYS
        .iter()
        .position(|name| {
            name.get(..3)
                .is_some_and(|short| short.eq_ignore_ascii_case(day))
        })
        .and_then(|index| u8::try_from(index).ok())
}

/// A month as its number, January as 1, from a number or a three-letter
/// name.
fn month_number(month: &str) -> Option<u8> {
    number(month, 1, 12).or_else(|| {
        MONTHS
            .iter()
            .position(|name| {
                name.get(..3)
                    .is_some_and(|short| short.eq_ignore_ascii_case(month))
            })
            .and_then(|index| u8::try_from(index + 1).ok())
    })
}

#[cfg(test)]
mod tests {
    use chrono::{FixedOffset, NaiveTime, TimeZone as _, Utc};

    use super::InvalidSchedule;
    use crate::Schedule;

    use super::{ScheduleDays, ScheduleShape};

    /// The shape of `cron`, which must parse.
    fn shape(cron: &str) -> Option<ScheduleShape> {
        Schedule::new(cron).parse().unwrap().shape()
    }

    /// A time of day for a `Times` shape.
    fn at(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
    }

    /// `Times` on `days`, at the given times.
    fn times(days: ScheduleDays, at: &[NaiveTime]) -> ScheduleShape {
        ScheduleShape::Times {
            days,
            times: at.to_vec(),
        }
    }

    #[test]
    fn the_common_shapes_are_read() {
        let nine = [at(9, 0)];
        let ten = [at(10, 0)];
        let table = [
            ("* * * * *", ScheduleShape::Minutes { step: 1 }),
            ("*/15 * * * *", ScheduleShape::Minutes { step: 15 }),
            ("0 * * * *", ScheduleShape::Hours { step: 1, minute: 0 }),
            (
                "30 * * * *",
                ScheduleShape::Hours {
                    step: 1,
                    minute: 30,
                },
            ),
            ("0 */2 * * *", ScheduleShape::Hours { step: 2, minute: 0 }),
            ("0 9 * * *", times(ScheduleDays::Every, &nine)),
            ("30 18 * * *", times(ScheduleDays::Every, &[at(18, 30)])),
            (
                "0 9,17 * * *",
                times(ScheduleDays::Every, &[at(9, 0), at(17, 0)]),
            ),
            ("0 9 * * 1-5", times(ScheduleDays::WorkingDays, &nine)),
            ("0 9 * * MON-FRI", times(ScheduleDays::WorkingDays, &nine)),
            ("0 9 * * MON", times(ScheduleDays::Weekdays(vec![1]), &nine)),
            (
                "0 9 * * mon,wed,fri",
                times(ScheduleDays::Weekdays(vec![1, 3, 5]), &nine),
            ),
            (
                "0 10 * * 0,6",
                times(ScheduleDays::Weekdays(vec![6, 0]), &ten),
            ),
            ("0 10 * * 7", times(ScheduleDays::Weekdays(vec![0]), &ten)),
            ("0 8 * * 0-6", times(ScheduleDays::Every, &[at(8, 0)])),
            ("0 9 1 * *", times(ScheduleDays::Monthly(1), &nine)),
            ("0 9 22 * *", times(ScheduleDays::Monthly(22), &nine)),
            ("0 9 13 * *", times(ScheduleDays::Monthly(13), &nine)),
            (
                "0 0 1 1 *",
                times(ScheduleDays::Yearly { day: 1, month: 1 }, &[at(0, 0)]),
            ),
            (
                "0 7 24 DEC *",
                times(ScheduleDays::Yearly { day: 24, month: 12 }, &[at(7, 0)]),
            ),
            ("@daily", times(ScheduleDays::Every, &[at(0, 0)])),
            (
                "@weekly",
                times(ScheduleDays::Weekdays(vec![0]), &[at(0, 0)]),
            ),
            (
                "  0 9 * * MON  ",
                times(ScheduleDays::Weekdays(vec![1]), &nine),
            ),
        ];
        for (cron, expected) in table {
            assert_eq!(shape(cron), Some(expected), "{cron:?}");
        }
    }

    #[test]
    fn an_unusual_shape_has_none() {
        for cron in [
            "*/15 9-17 * * 1-5",
            "0 12 L * *",
            "0 9 1 * MON",
            "*/7 * * * *",
        ] {
            assert_eq!(shape(cron), None, "{cron:?}");
        }
        assert_eq!(
            Schedule::new("  0 12 L * *  ")
                .parse()
                .unwrap()
                .expression(),
            "0 12 L * *"
        );
    }

    #[test]
    fn a_blank_or_short_schedule_says_what_is_wrong() {
        assert_eq!(
            Schedule::new("  ").parse().unwrap_err(),
            InvalidSchedule::Blank
        );
        assert_eq!(
            Schedule::new("0 9 * *").parse().unwrap_err(),
            InvalidSchedule::FieldCount(4)
        );
        assert!(matches!(
            Schedule::new("61 * * * *").parse().unwrap_err(),
            InvalidSchedule::Unreadable(_)
        ));
        assert!(matches!(
            Schedule::new("every day").parse().unwrap_err(),
            InvalidSchedule::FieldCount(2)
        ));
    }

    #[test]
    fn a_schedule_with_seconds_or_a_year_is_refused_as_not_five_fields() {
        for (cron, fields) in [
            ("* * * * * *", 6),
            ("0 0 9 * * *", 6),
            ("0 9 * * * 2027", 6),
        ] {
            assert_eq!(
                Schedule::new(cron).parse().unwrap_err(),
                InvalidSchedule::FieldCount(fields),
                "{cron:?}"
            );
        }
        assert_eq!(
            Schedule::new("0 0 9 * * * 2027").parse().unwrap_err(),
            InvalidSchedule::FieldCount(7)
        );
        assert!(Schedule::new("0 9 * * *").parse().is_ok());
        assert!(Schedule::new("@daily").parse().is_ok());
    }

    #[test]
    fn the_next_match_is_on_the_wall_clock_of_the_zone_given() {
        let schedule = Schedule::new("0 9 * * 1-5").parse().unwrap();
        let zurich = FixedOffset::east_opt(2 * 3600).unwrap();
        // Saturday 10 October 2026, 12:00 in Zurich.
        let now = zurich
            .with_ymd_and_hms(2026, 10, 10, 12, 0, 0)
            .unwrap()
            .with_timezone(&Utc);

        let next = schedule.next_after(now, &zurich).unwrap();

        assert_eq!(
            next,
            zurich.with_ymd_and_hms(2026, 10, 12, 9, 0, 0).unwrap()
        );
    }
}
