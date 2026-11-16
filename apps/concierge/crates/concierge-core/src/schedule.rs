//! Reading a [`Schedule`]: whether its cron expression is one, what it says
//! in words, and when it next matches (ADR 0021, 0044).
//!
//! The daemon fires a schedule with [`ParsedSchedule::next_after`], and both
//! UIs read the same expression with [`Schedule::parse`] while the user
//! types it, so the editor refuses exactly what the daemon would. Nothing
//! here reads the clock or the time zone: callers pass both in.

use std::error::Error;
use std::fmt;

use chrono::{DateTime, TimeZone, Utc};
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

    /// The schedule in words, such as "Every weekday at 09:00". The common
    /// shapes get a sentence of their own; anything else gets the parser's
    /// generic description.
    #[must_use]
    pub fn describe(&self) -> String {
        let expression = nickname(&self.expression).unwrap_or(&self.expression);
        let fields: Vec<&str> = expression.split_whitespace().collect();
        let words = match fields.as_slice() {
            [minute, hour, day, month, weekday] => {
                describe_fields(minute, hour, day, month, weekday)
            }
            _ => None,
        };
        words.unwrap_or_else(|| generic(&self.cron))
    }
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

/// The parser's own description, as a sentence fragment like ours.
fn generic(cron: &Cron) -> String {
    let words = cron.describe();
    let words = words.trim().trim_end_matches('.');
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The common shapes in words, or `None` for the parser to describe.
fn describe_fields(
    minute: &str,
    hour: &str,
    day: &str,
    month: &str,
    weekday: &str,
) -> Option<String> {
    let days = Days::read(day, month, weekday)?;
    if let Some(step) = step(minute) {
        // Every few minutes, all day, every day.
        return (hour == "*" && days == Days::Every && 60 % step == 0).then(|| {
            if step == 1 {
                "Every minute".to_owned()
            } else {
                format!("Every {step} minutes")
            }
        });
    }
    if minute == "*" {
        return (hour == "*" && days == Days::Every).then(|| "Every minute".to_owned());
    }
    let minute = number(minute, 0, 59)?;
    if hour == "*" {
        return (days == Days::Every).then(|| format!("Every hour {}", past_the_hour(minute)));
    }
    if let Some(step) = step(hour) {
        return (days == Days::Every && 24 % step == 0 && step > 1)
            .then(|| format!("Every {step} hours {}", past_the_hour(minute)));
    }
    let hours = list(hour, 0, 23)?;
    let times: Vec<String> = hours
        .iter()
        .map(|hour| format!("{hour:02}:{minute:02}"))
        .collect();
    Some(format!("{} at {}", days.words(), join(&times)))
}

/// Which days a schedule with a fixed time runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Days {
    Every,
    /// These weekdays, by their cron numbers, Sunday as 0.
    Weekdays(Vec<u8>),
    /// This day of every month.
    Monthly(u8),
    /// This day of this month, January as 1.
    Yearly(u8, u8),
}

impl Days {
    fn read(day: &str, month: &str, weekday: &str) -> Option<Self> {
        let any = |field: &str| field == "*" || field == "?";
        match (any(day), any(month), any(weekday)) {
            (true, true, true) => Some(Self::Every),
            (true, true, false) => {
                let days = weekdays(weekday)?;
                Some(if days.len() == WEEKDAYS.len() {
                    Self::Every
                } else {
                    Self::Weekdays(days)
                })
            }
            (false, true, true) => Some(Self::Monthly(number(day, 1, 31)?)),
            (false, false, true) => {
                let month = month_number(month)?;
                Some(Self::Yearly(number(day, 1, 31)?, month))
            }
            _ => None,
        }
    }

    fn words(&self) -> String {
        match self {
            Self::Every => "Every day".to_owned(),
            Self::Weekdays(days) if days.as_slice() == WORKING_DAYS => "Every weekday".to_owned(),
            Self::Weekdays(days) => {
                // Monday first, as a week is read.
                let mut ordered = days.clone();
                ordered.sort_by_key(|day| (day + 6) % 7);
                let names: Vec<String> = ordered
                    .iter()
                    .filter_map(|day| WEEKDAYS.get(usize::from(*day)))
                    .map(|name| (*name).to_owned())
                    .collect();
                format!("Every {}", join(&names))
            }
            Self::Monthly(day) => format!("Every month on the {}", ordinal(*day)),
            Self::Yearly(day, month) => {
                let name = MONTHS
                    .get(usize::from(month.saturating_sub(1)))
                    .copied()
                    .unwrap_or_default();
                format!("Every year on {day} {name}")
            }
        }
    }
}

/// "on the hour", or "at :15" for a quarter past.
fn past_the_hour(minute: u8) -> String {
    if minute == 0 {
        "on the hour".to_owned()
    } else {
        format!("at :{minute:02}")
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

/// 1st, 2nd, 3rd, 4th, 11th, 21st…
fn ordinal(day: u8) -> String {
    let suffix = match (day % 10, day % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{day}{suffix}")
}

/// "a", "a and b", "a, b and c".
fn join(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use chrono::{FixedOffset, TimeZone as _, Utc};

    use super::InvalidSchedule;
    use crate::Schedule;

    fn words(cron: &str) -> String {
        Schedule::new(cron).parse().unwrap().describe()
    }

    #[test]
    fn the_common_shapes_read_as_a_person_says_them() {
        let table = [
            ("* * * * *", "Every minute"),
            ("*/15 * * * *", "Every 15 minutes"),
            ("0 * * * *", "Every hour on the hour"),
            ("30 * * * *", "Every hour at :30"),
            ("0 */2 * * *", "Every 2 hours on the hour"),
            ("0 9 * * *", "Every day at 09:00"),
            ("30 18 * * *", "Every day at 18:30"),
            ("0 9,17 * * *", "Every day at 09:00 and 17:00"),
            ("0 9 * * 1-5", "Every weekday at 09:00"),
            ("0 9 * * MON-FRI", "Every weekday at 09:00"),
            ("0 9 * * MON", "Every Monday at 09:00"),
            (
                "0 9 * * mon,wed,fri",
                "Every Monday, Wednesday and Friday at 09:00",
            ),
            ("0 10 * * 0,6", "Every Saturday and Sunday at 10:00"),
            ("0 10 * * 7", "Every Sunday at 10:00"),
            ("0 8 * * 0-6", "Every day at 08:00"),
            ("0 9 1 * *", "Every month on the 1st at 09:00"),
            ("0 9 22 * *", "Every month on the 22nd at 09:00"),
            ("0 9 13 * *", "Every month on the 13th at 09:00"),
            ("0 0 1 1 *", "Every year on 1 January at 00:00"),
            ("0 7 24 DEC *", "Every year on 24 December at 07:00"),
            ("@daily", "Every day at 00:00"),
            ("@weekly", "Every Sunday at 00:00"),
            ("  0 9 * * MON  ", "Every Monday at 09:00"),
        ];
        for (cron, expected) in table {
            assert_eq!(words(cron), expected, "{cron:?}");
        }
    }

    #[test]
    fn an_unusual_shape_still_gets_a_description() {
        for cron in [
            "*/15 9-17 * * 1-5",
            "0 12 L * *",
            "0 9 1 * MON",
            "*/7 * * * *",
        ] {
            let words = words(cron);
            assert!(!words.is_empty(), "{cron:?}");
            assert!(!words.ends_with('.'), "{cron:?}: {words}");
            assert!(words.starts_with(char::is_uppercase), "{cron:?}: {words}");
        }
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
