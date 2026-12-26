//! Nice axis ticks: round steps that cover the data, and their labels.

use chrono::{DateTime, NaiveDate, NaiveDateTime};

use crate::spec::{ChartSpec, FieldType, Mark};

/// How many ticks an axis aims for.
const TARGET_TICKS: usize = 5;

/// The most ticks an axis ever gets, whatever the data.
const MAX_TICKS: usize = 50;

/// The moment a label names, to the precision it shows, in the chart's UTC.
/// A renderer writes it the way the system writes dates and times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// A day.
    Day(NaiveDate),
    /// A day and the time within it.
    DayAndTime(NaiveDateTime),
    /// A time of day, to the minute.
    Time(NaiveDateTime),
    /// A time of day, to the second.
    Seconds(NaiveDateTime),
}

/// One tick of an axis, before it is placed.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisTick {
    /// Its value, in the field's units (milliseconds for a time).
    pub value: f64,
    pub label: String,
    /// The moment it names, for a time axis whose step a system has a form
    /// for. `None` for a number, for steps under a second and for whole
    /// years: the label stands.
    pub moment: Option<Moment>,
}

/// A continuous axis: the domain it covers, from its first tick to its
/// last, and the ticks.
#[derive(Debug, Clone, PartialEq)]
pub struct Axis {
    /// The value at the axis' start.
    pub min: f64,
    /// The value at the axis' end, above `min`.
    pub max: f64,
    /// The ticks, ascending, the first at `min` and the last at `max`.
    pub ticks: Vec<AxisTick>,
}

impl Axis {
    /// Where `value` sits along the axis, from 0 at `min` to 1 at `max`.
    #[must_use]
    pub fn fraction(&self, value: f64) -> f64 {
        let span = self.max - self.min;
        if span > 0.0 {
            (value - self.min) / span
        } else {
            0.5
        }
    }
}

impl ChartSpec {
    /// The vertical axis. Bars and areas always reach zero.
    #[must_use]
    pub fn y_axis(&self) -> Axis {
        let (mut min, mut max) = extent(self.points.iter().map(|point| point.y));
        if matches!(self.mark, Mark::Bar | Mark::Area) {
            min = min.min(0.0);
            max = max.max(0.0);
        }
        number_axis(min, max)
    }

    /// The horizontal axis when it is a number line, or `None` when it is
    /// in bands ([`ChartSpec::has_bands`]).
    #[must_use]
    pub fn x_axis(&self) -> Option<Axis> {
        if self.has_bands() {
            return None;
        }
        let (min, max) = extent(self.points.iter().filter_map(|point| point.x.position()));
        Some(match self.x.kind {
            FieldType::Temporal => time_axis(min, max),
            _ => number_axis(min, max),
        })
    }
}

/// The least and greatest of `values`, or `(0, 0)` for none.
fn extent(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values
        .fold(None, |range: Option<(f64, f64)>, value| {
            Some(range.map_or((value, value), |(min, max)| {
                (min.min(value), max.max(value))
            }))
        })
        .unwrap_or((0.0, 0.0))
}

/// The number line from `min` to `max` with its ticks and their labels,
/// written in full where the step's decimals would make two alike.
fn number_axis(min: f64, max: f64) -> Axis {
    let values = nice_ticks(min, max, TARGET_TICKS);
    let step = match values.as_slice() {
        [first, second, ..] => second - first,
        _ => 1.0,
    };
    let mut labels: Vec<String> = values
        .iter()
        .map(|&value| tick_label(value, step))
        .collect();
    if labels
        .iter()
        .zip(labels.iter().skip(1))
        .any(|(a, b)| a == b)
    {
        labels = values.iter().map(|&value| format_number(value)).collect();
    }
    let ticks = values
        .iter()
        .zip(labels)
        .map(|(&value, label)| AxisTick {
            value,
            label,
            moment: None,
        })
        .collect();
    let (min, max) = ends(&values);
    Axis { min, max, ticks }
}

/// The first and last of `values`.
fn ends(values: &[f64]) -> (f64, f64) {
    match (values.first(), values.last()) {
        (Some(first), Some(last)) => (*first, *last),
        _ => (0.0, 1.0),
    }
}

/// Round ticks from below `min` to above `max`, about `target` of them, a
/// step of 1, 2 or 5 times a power of ten apart, rounded to the step's
/// decimals so that 0.1 + 0.2 stays 0.3. Values that are all the
/// same get a span around them. Never empty, and at most 50 ticks.
///
/// A span too small or too large for the step's arithmetic gets its two ends:
/// a subnormal one underflows the step to zero, and one past [`MAX_DECIMALS`]
/// places rounds neighbouring ticks to one value. An axis whose ends are NaN
/// or equal would draw nothing sensible, or panic a clamp.
#[must_use]
pub fn nice_ticks(min: f64, max: f64, target: usize) -> Vec<f64> {
    let (min, max) = spread(min, max);
    let intervals = count(target.saturating_sub(1).max(1));
    let step = nice_step((max - min) / intervals);
    let start = (min / step).floor() * step;
    let end = (max / step).ceil() * step;
    let mut ticks = Vec::new();
    let mut index = 0.0;
    while ticks.len() < MAX_TICKS {
        let value = round_to(start + index * step, step);
        ticks.push(value);
        if value >= end - step / 2.0 {
            break;
        }
        index += 1.0;
    }
    let apart = ticks.len() > 1 && ticks.iter().zip(ticks.iter().skip(1)).all(|(a, b)| a < b);
    if apart && ticks.iter().all(|tick| tick.is_finite()) {
        ticks
    } else {
        vec![min, max]
    }
}

/// `min` and `max` in order, finite, and apart.
fn spread(min: f64, max: f64) -> (f64, f64) {
    let (min, max) = match (min.is_finite(), max.is_finite()) {
        (true, true) => (min.min(max), min.max(max)),
        _ => (0.0, 1.0),
    };
    if max > min {
        return (min, max);
    }
    if min == 0.0 {
        (0.0, 1.0)
    } else {
        let half = min.abs() / 2.0;
        (min - half, max + half)
    }
}

/// The step of 1, 2 or 5 times a power of ten nearest `raw`.
fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let magnitude = 10f64.powf(raw.log10().floor());
    let residual = raw / magnitude;
    // The nearest of 1, 2, 5 and 10 on a log scale, as d3 picks it.
    let nice = if residual >= 50f64.sqrt() {
        10.0
    } else if residual >= 10f64.sqrt() {
        5.0
    } else if residual >= 2f64.sqrt() {
        2.0
    } else {
        1.0
    };
    nice * magnitude
}

/// The most decimals a tick is written with. A smaller cap rounds neighbouring
/// ticks of a tiny step to one value; past this `10^n` leaves `f64`.
const MAX_DECIMALS: u8 = 200;

/// How many decimals a tick `step` apart needs, at most [`MAX_DECIMALS`].
fn decimals(step: f64) -> usize {
    if !step.is_finite() || step <= 0.0 || step >= 1.0 {
        return 0;
    }
    let digits = (-step.log10()).ceil();
    usize::from(
        (0..MAX_DECIMALS)
            .find(|places| f64::from(*places) >= digits)
            .unwrap_or(MAX_DECIMALS),
    )
}

fn round_to(value: f64, step: f64) -> f64 {
    let scale = 10f64.powi(i32::try_from(decimals(step)).unwrap_or(0));
    (value * scale).round() / scale
}

/// A tick's label: as many decimals as its step needs, and never `-0`.
fn tick_label(value: f64, step: f64) -> String {
    let places = decimals(step);
    let value = if value == 0.0 { 0.0 } else { value };
    format!("{value:.places$}")
}

/// `value` as a table cell or a tooltip shows it: as short as it reads
/// exactly, with no exponent and never `-0`.
#[must_use]
pub fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    format!("{value}")
}

/// The steps a time axis takes, in milliseconds, and the label each
/// writes. A month is 30 days and a year 365.
const TIME_STEPS: [(f64, &str); 21] = [
    (1.0, "%H:%M:%S%.3f"),
    (10.0, "%H:%M:%S%.3f"),
    (100.0, "%H:%M:%S%.3f"),
    (1_000.0, "%H:%M:%S"),
    (5_000.0, "%H:%M:%S"),
    (15_000.0, "%H:%M:%S"),
    (30_000.0, "%H:%M:%S"),
    (60_000.0, "%H:%M"),
    (300_000.0, "%H:%M"),
    (900_000.0, "%H:%M"),
    (3_600_000.0, "%H:%M"),
    (10_800_000.0, "%b %-d %H:%M"),
    (21_600_000.0, "%b %-d %H:%M"),
    (43_200_000.0, "%b %-d %H:%M"),
    (86_400_000.0, "%b %-d"),
    (172_800_000.0, "%b %-d"),
    (604_800_000.0, "%b %-d"),
    (2_592_000_000.0, "%b %Y"),
    (7_776_000_000.0, "%b %Y"),
    (31_536_000_000.0, "%Y"),
    (157_680_000_000.0, "%Y"),
];

/// A day, in milliseconds.
const DAY: f64 = 86_400_000.0;

/// A time axis, in UTC.
// shortcut: month and year steps are 30 and 365 days, so their ticks drift
// off the first of the month; align them to calendar months if that shows.
fn time_axis(min: f64, max: f64) -> Axis {
    let (min, max) = if max > min {
        (min, max)
    } else {
        (min - 43_200_000.0, max + 43_200_000.0)
    };
    let wanted = (max - min) / count(TARGET_TICKS - 1);
    let (step, format) = TIME_STEPS
        .iter()
        .find(|(step, _)| *step >= wanted)
        .copied()
        .unwrap_or((nice_step(wanted), "%Y"));
    // Steps of a day or more start on the first day, not on a multiple
    // of the step since the epoch.
    let unit = step.min(DAY);
    let start = (min / unit).floor() * unit;
    let mut ticks = Vec::new();
    let mut value = start;
    while ticks.len() < MAX_TICKS {
        ticks.push(AxisTick {
            value,
            label: time_label(value, format),
            moment: moment_of(value, step),
        });
        if value >= max {
            break;
        }
        value += step;
    }
    let last = ticks.last().map_or(max, |tick| tick.value);
    Axis {
        min: start,
        max: last,
        ticks,
    }
}

/// The time `millis` since the Unix epoch names, in UTC, or `None` when
/// chrono can't place it: every time it can is well inside `i64`'s range, so
/// a number outside that names none.
fn instant(millis: f64) -> Option<DateTime<chrono::Utc>> {
    let whole = format!("{:.0}", millis.round()).parse::<i64>().ok()?;
    DateTime::from_timestamp_millis(whole)
}

/// The label of the tick at `millis`, written with `format`.
fn time_label(millis: f64, format: &str) -> String {
    instant(millis)
        .map(|time| time.format(format).to_string())
        .unwrap_or_default()
}

/// What the tick at `millis` of a time axis with this `step`, in
/// milliseconds, names: a second, a minute, a day and time, or a day. A
/// month step is a day on purpose: it is 30 days wide and drifts off the
/// first of the month, so the day is what the tick stands on.
fn moment_of(millis: f64, step: f64) -> Option<Moment> {
    let at = instant(millis)?.naive_utc();
    if step < 1_000.0 || step >= 31_536_000_000.0 {
        None
    } else if step < 60_000.0 {
        Some(Moment::Seconds(at))
    } else if step < 10_800_000.0 {
        Some(Moment::Time(at))
    } else if step < DAY {
        Some(Moment::DayAndTime(at))
    } else {
        Some(Moment::Day(at.date()))
    }
}

/// `n` as a float, saturating at `u32::MAX`, exact below it.
pub(crate) fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::{
        Moment, TARGET_TICKS, decimals, format_number, nice_ticks, number_axis, tick_label,
        time_label,
    };
    use crate::parse;

    #[test]
    fn ticks_take_round_steps_that_cover_the_data() {
        assert_eq!(
            nice_ticks(0.0, 1240.0, 5),
            vec![0.0, 200.0, 400.0, 600.0, 800.0, 1000.0, 1200.0, 1400.0]
        );
        assert_eq!(
            nice_ticks(3.0, 97.0, 5),
            vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]
        );
        assert_eq!(nice_ticks(-7.0, 7.0, 5), vec![-10.0, -5.0, 0.0, 5.0, 10.0]);
    }

    #[test]
    fn small_steps_stay_exact() {
        assert_eq!(nice_ticks(0.0, 0.3, 4), vec![0.0, 0.1, 0.2, 0.3]);
        assert_eq!(decimals(0.1), 1);
        assert_eq!(decimals(0.05), 2);
        assert_eq!(decimals(20.0), 0);
        assert_eq!(tick_label(0.1 + 0.2, 0.1), "0.3");
    }

    #[test]
    fn values_that_are_all_the_same_get_a_span_around_them() {
        assert_eq!(nice_ticks(0.0, 0.0, 5), vec![0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
        assert_eq!(
            nice_ticks(10.0, 10.0, 5),
            vec![4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0]
        );
    }

    #[test]
    fn ticks_are_never_more_than_fifty_nor_empty_whatever_the_input() {
        for (min, max) in [
            (f64::NAN, 1.0),
            (f64::NEG_INFINITY, f64::INFINITY),
            (1e300, -1e300),
            (0.0, 1e-300),
        ] {
            let ticks = nice_ticks(min, max, 5);
            assert!(
                !ticks.is_empty() && ticks.len() <= 50,
                "{min} {max}: {ticks:?}"
            );
        }
    }

    #[test]
    fn zero_never_shows_as_minus_zero() {
        assert_eq!(tick_label(-0.0, 1.0), "0");
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(format_number(1240.0), "1240");
        assert_eq!(format_number(0.25), "0.25");
    }

    #[test]
    fn bars_reach_zero_and_lines_hug_their_data() {
        let spec = |mark: &str| {
            parse(&format!(
                r#"{{"mark":"{mark}","data":{{"values":[{{"a":1,"b":40}},{{"a":2,"b":60}}]}},
                "encoding":{{"x":{{"field":"a","type":"quantitative"}},
                "y":{{"field":"b","type":"quantitative"}}}}}}"#
            ))
            .unwrap()
        };
        assert!(spec("bar").y_axis().min <= 0.0);
        let line = spec("line").y_axis();
        assert!((line.min - 40.0).abs() < 1e-9, "{line:?}");
        assert!((line.max - 60.0).abs() < 1e-9, "{line:?}");
    }

    #[test]
    fn a_time_axis_labels_days_by_month_and_day() {
        let spec = parse(
            r#"{"mark":"line","data":{"values":[{"d":"2026-03-01","v":1},{"d":"2026-03-09","v":2}]},
            "encoding":{"x":{"field":"d","type":"temporal"},"y":{"field":"v","type":"quantitative"}}}"#,
        )
        .unwrap();
        let axis = spec.x_axis().unwrap();
        let labels: Vec<&str> = axis.ticks.iter().map(|tick| tick.label.as_str()).collect();
        assert_eq!(labels, ["Mar 1", "Mar 3", "Mar 5", "Mar 7", "Mar 9"]);
    }

    #[test]
    fn a_time_axis_names_its_moments() {
        let axis = |first: &str, last: &str| {
            parse(&format!(
                r#"{{"mark":"line","data":{{"values":[{{"d":"{first}","v":1}},{{"d":"{last}","v":2}}]}},
                "encoding":{{"x":{{"field":"d","type":"temporal"}},"y":{{"field":"v","type":"quantitative"}}}}}}"#
            ))
            .unwrap()
            .x_axis()
            .unwrap()
        };
        let days = axis("2026-03-01", "2026-03-09");
        let day = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        assert_eq!(days.ticks[0].moment, Some(Moment::Day(day)));
        let seconds = axis("2026-03-01T12:00:00Z", "2026-03-01T12:00:05Z");
        let noon = day.and_hms_opt(12, 0, 0).unwrap();
        assert_eq!(seconds.ticks[0].moment, Some(Moment::Seconds(noon)));
        let years = axis("2020-01-01", "2030-01-01");
        assert!(years.ticks.iter().all(|tick| tick.moment.is_none()));
    }

    #[test]
    fn a_time_axis_over_seconds_ticks_in_seconds() {
        let spec = parse(
            r#"{"mark":"line","data":{"values":[{"d":"2026-03-01T12:00:00Z","v":1},{"d":"2026-03-01T12:00:05Z","v":2}]},
            "encoding":{"x":{"field":"d","type":"temporal"},"y":{"field":"v","type":"quantitative"}}}"#,
        )
        .unwrap();
        let axis = spec.x_axis().unwrap();
        let labels: Vec<&str> = axis.ticks.iter().map(|tick| tick.label.as_str()).collect();
        // The axis ends where the data does, not a minute on.
        assert_eq!(labels, ["12:00:00", "12:00:05"]);
    }

    #[test]
    fn a_tiny_step_keeps_its_ticks_apart() {
        let ticks = nice_ticks(0.0, 1e-10, TARGET_TICKS);

        assert!(ticks.windows(2).all(|pair| pair[0] < pair[1]), "{ticks:?}");
    }

    #[test]
    fn a_step_past_the_decimals_keeps_values_and_labels_apart() {
        for max in [1e-200, 1e-250] {
            let axis = number_axis(0.0, max);

            assert!(
                axis.ticks
                    .windows(2)
                    .all(|pair| pair[0].value < pair[1].value && pair[0].label != pair[1].label),
                "{:?}",
                axis.ticks
            );
        }
    }

    #[test]
    fn a_time_no_calendar_holds_has_no_label() {
        assert_eq!(time_label(1e20, "%Y"), "");
    }
}
