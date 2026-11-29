//! A schedule the picker can show: some days of the week at one time of
//! day, which cron writes as `minute hour * * weekdays`. Any other cron line
//! stays in the cron field under Advanced.

use crate::words::msg;
use ensemblr_lang::Msg;

/// The days in the picker's order, Monday first, as it shows them.
pub(crate) const DAYS: [Msg; 7] = [
    msg("automations-day-mon"),
    msg("automations-day-tue"),
    msg("automations-day-wed"),
    msg("automations-day-thu"),
    msg("automations-day-fri"),
    msg("automations-day-sat"),
    msg("automations-day-sun"),
];

/// The minutes the picker offers; a schedule at another minute keeps it.
pub(crate) const MINUTES: [u8; 4] = [0, 15, 30, 45];

/// Days of the week at one time of day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SimpleSchedule {
    /// Whether it runs on each day, Monday first.
    pub(crate) days: [bool; 7],
    /// The hour, 0 to 23.
    pub(crate) hour: u8,
    /// The minute, 0 to 59.
    pub(crate) minute: u8,
}

impl SimpleSchedule {
    /// What a new schedule starts at: weekdays at 09:00.
    pub(crate) const WEEKDAYS_AT_NINE: Self = Self {
        days: [true, true, true, true, true, false, false],
        hour: 9,
        minute: 0,
    };

    /// `cron` as days at a time, when it is one: fixed minute and hour,
    /// every day of the month and month, and any weekdays. Cron numbers
    /// Sunday 0 or 7 and Monday 1.
    pub(crate) fn parse(cron: &str) -> Option<Self> {
        let fields: Vec<&str> = cron.split_whitespace().collect();
        let [minute, hour, "*", "*", weekdays] = fields.as_slice() else {
            return None;
        };
        let minute = minute.parse::<u8>().ok().filter(|minute| *minute < 60)?;
        let hour = hour.parse::<u8>().ok().filter(|hour| *hour < 24)?;
        let days = parse_weekdays(weekdays)?;
        Some(Self { days, hour, minute })
    }

    /// The cron line for these days at this time.
    pub(crate) fn cron(&self) -> String {
        format!("{} {} * * {}", self.minute, self.hour, weekdays(self.days))
    }

    /// The same at another time.
    pub(crate) const fn at(self, hour: u8, minute: u8) -> Self {
        Self {
            hour,
            minute,
            ..self
        }
    }

    /// The same with `day` (Monday 0) turned on or off. The last day left
    /// stays on: a schedule runs on some day.
    pub(crate) fn toggled(self, day: usize) -> Self {
        let mut days = self.days;
        if let Some(on) = days.get_mut(day) {
            *on = !*on;
        }
        if days.iter().any(|on| *on) {
            Self { days, ..self }
        } else {
            self
        }
    }
}

/// Cron's weekday field as days, Monday first: `*`, or days and ranges
/// joined by commas, each day a number or its three-letter name.
fn parse_weekdays(field: &str) -> Option<[bool; 7]> {
    if field == "*" {
        return Some([true; 7]);
    }
    let mut days = [false; 7];
    for part in field.split(',') {
        let (from, to) = if let Some((from, to)) = part.split_once('-') {
            (weekday(from)?, weekday(to)?)
        } else {
            let day = weekday(part)?;
            (day, day)
        };
        if from > to || to > 7 {
            return None;
        }
        for day in from..=to {
            if let Some(on) = days.get_mut(usize::from((day + 6) % 7)) {
                *on = true;
            }
        }
    }
    Some(days)
}

/// One day of cron's weekday field as its number, Sunday 0: a number, or
/// a three-letter name in any case.
fn weekday(day: &str) -> Option<u8> {
    const NAMES: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
    day.parse::<u8>().ok().or_else(|| {
        NAMES
            .iter()
            .position(|name| name.eq_ignore_ascii_case(day))
            .and_then(|at| u8::try_from(at).ok())
    })
}

/// Days, Monday first, as cron's weekday field: `*` for every day, else
/// runs of days as ranges, Sunday as 0.
fn weekdays(days: [bool; 7]) -> String {
    if days.iter().all(|on| *on) {
        return "*".to_owned();
    }
    // Cron's order, Sunday first, so a run can't wrap past Saturday.
    let cron = (0..7).map(|day| days.get((day + 6) % 7).copied().unwrap_or(false));
    let mut parts = Vec::new();
    let mut started = None;
    // A day off after the last ends a run that reaches Saturday.
    for (day, on) in cron.chain(std::iter::once(false)).enumerate() {
        match (on, started) {
            (true, None) => started = Some(day),
            (false, Some(start)) => {
                let end = day - 1;
                parts.push(if start == end {
                    start.to_string()
                } else {
                    format!("{start}-{end}")
                });
                started = None;
            }
            _ => {}
        }
    }
    parts.join(",")
}

#[cfg(test)]
mod tests {
    use super::SimpleSchedule;

    #[test]
    fn weekdays_at_nine_reads_and_writes_as_cron_does() {
        let schedule = SimpleSchedule::parse("0 9 * * 1-5").unwrap();
        assert_eq!(schedule, SimpleSchedule::WEEKDAYS_AT_NINE);
        assert_eq!(schedule.cron(), "0 9 * * 1-5");
    }

    #[test]
    fn day_names_read_as_their_numbers() {
        let monday = SimpleSchedule::parse("0 9 * * MON").unwrap();
        assert_eq!(
            monday.days,
            [true, false, false, false, false, false, false]
        );
        assert_eq!(monday.cron(), "0 9 * * 1");
        let weekdays = SimpleSchedule::parse("30 8 * * mon-fri").unwrap();
        assert_eq!(weekdays, SimpleSchedule::WEEKDAYS_AT_NINE.at(8, 30));
        let weekend = SimpleSchedule::parse("0 10 * * Sat,SUN").unwrap();
        assert_eq!(
            weekend.days,
            [false, false, false, false, false, true, true]
        );
        assert_eq!(SimpleSchedule::parse("0 9 * * MONDAY"), None);
    }

    #[test]
    fn every_day_is_a_star_and_sunday_is_zero_or_seven() {
        assert_eq!(SimpleSchedule::parse("30 7 * * *").unwrap().days, [true; 7]);
        let sunday = SimpleSchedule::parse("0 8 * * 7").unwrap();
        assert_eq!(sunday, SimpleSchedule::parse("0 8 * * 0").unwrap());
        assert_eq!(sunday.cron(), "0 8 * * 0");
        let all = SimpleSchedule::parse("0 8 * * 0-6").unwrap();
        assert_eq!(all.cron(), "0 8 * * *");
    }

    #[test]
    fn lists_and_ranges_round_trip() {
        let schedule = SimpleSchedule::parse("15 18 * * 1,3,5-6").unwrap();
        assert_eq!(schedule.days, [true, false, true, false, true, true, false]);
        assert_eq!(schedule.cron(), "15 18 * * 1,3,5-6");
        let weekend = SimpleSchedule::parse("0 10 * * 6,0").unwrap();
        assert_eq!(weekend.cron(), "0 10 * * 0,6");
    }

    #[test]
    fn what_the_picker_cant_show_stays_cron() {
        for cron in [
            "*/15 * * * *",
            "0 9 1 * *",
            "0 9 * 6 1",
            "0 9-17 * * 1-5",
            "0 9 * * MONDAY",
            "60 9 * * 1",
            "0 24 * * 1",
            "0 9 * * 5-1",
            "0 9 * *",
            "",
        ] {
            assert_eq!(SimpleSchedule::parse(cron), None, "{cron}");
        }
    }

    #[test]
    fn the_last_day_left_stays_on_and_time_changes_keep_the_days() {
        let monday = SimpleSchedule::parse("0 9 * * 1").unwrap();
        assert_eq!(monday.toggled(0), monday);
        let both = monday.toggled(6);
        assert_eq!(both.cron(), "0 9 * * 0-1");
        assert_eq!(both.at(17, 30).cron(), "30 17 * * 0-1");
    }
}
