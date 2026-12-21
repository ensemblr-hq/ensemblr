//! A schedule in words: the shape the core reads, said in the app's
//! language, with every time as the system writes it (ADR 0212).

use chrono::{NaiveDate, NaiveTime};
use concierge_core::{ParsedSchedule, ScheduleDays, ScheduleShape};
use ensemblr_ui::clock;

use crate::words::{tr, tr_with};

/// Returns `schedule` as a sentence: "Every Monday and Friday at 09:00".
/// A line the core has no shape for reads as a custom schedule, naming its
/// cron expression.
pub(crate) fn schedule_words(schedule: &ParsedSchedule) -> String {
    match schedule.shape() {
        None => tr_with(
            "automations-words-custom",
            &[("cron", schedule.expression().into())],
        ),
        Some(ScheduleShape::Minutes { step }) => {
            tr_with("automations-words-minutes", &[("step", step.into())])
        }
        Some(ScheduleShape::Hours { step, minute }) => tr_with(
            "automations-words-hours",
            &[
                ("step", step.into()),
                ("minute", minute.into()),
                ("past", format!("{minute:02}").into()),
            ],
        ),
        Some(ScheduleShape::Times { days, times }) => times_words(&days, &times),
    }
}

/// Returns the sentence for `days` at each of `times`.
fn times_words(days: &ScheduleDays, times: &[NaiveTime]) -> String {
    let times_text = joined(&times.iter().map(|at| clock_time(*at)).collect::<Vec<_>>());
    let times_arg = ("times", times_text.into());
    match days {
        ScheduleDays::Every => tr_with("automations-words-daily", &[times_arg]),
        ScheduleDays::WorkingDays => tr_with("automations-words-working-days", &[times_arg]),
        ScheduleDays::Weekdays(numbers) => {
            let names: Vec<String> = numbers.iter().map(|day| weekday(*day)).collect();
            tr_with(
                "automations-words-weekly",
                &[("days", joined(&names).into()), times_arg],
            )
        }
        ScheduleDays::Monthly(day) => tr_with(
            "automations-words-monthly",
            &[("day", (*day).into()), times_arg],
        ),
        ScheduleDays::Yearly { day, month } => tr_with(
            "automations-words-yearly",
            &[
                ("day", (*day).into()),
                ("month", (*month).into()),
                times_arg,
            ],
        ),
    }
}

/// Returns `at` as the system writes a time of day.
fn clock_time(at: NaiveTime) -> String {
    clock::time(NaiveDate::default().and_time(at))
}

/// Returns the weekday with cron number `cron_number` (Sunday is 0), as the
/// app's language names it inside a sentence.
pub(crate) fn weekday(cron_number: u8) -> String {
    tr_with("automations-weekday", &[("day", cron_number.into())])
}

/// Returns `items` as one phrase: "a", "a and b", "a, b and c".
pub(crate) fn joined(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => tr_with(
            "automations-join-and",
            &[
                ("rest", rest.join(tr("automations-join-comma")).into()),
                ("last", last.as_str().into()),
            ],
        ),
    }
}

/// Returns how the system writes `hour` o'clock, without its minutes: `14`
/// or `2 PM`.
pub(crate) fn hour_label(hour: u8) -> String {
    let at = NaiveTime::from_hms_opt(hour.into(), 0, 0).unwrap_or_default();
    without_minutes(&clock_time(at))
}

/// Returns `text` without its last `:00`, else its last `.00`, else whole.
/// "14:00" gives "14" and "2:00 PM" gives "2 PM".
pub(crate) fn without_minutes(text: &str) -> String {
    for mark in [":00", ".00"] {
        if let Some(at) = text.rfind(mark) {
            let (head, tail) = text.split_at(at);
            return format!("{head}{}", tail.get(mark.len()..).unwrap_or_default());
        }
    }
    text.to_owned()
}

/// Returns nine o'clock as the system writes it, for the hints that give
/// an example.
pub(crate) fn nine() -> String {
    clock_time(NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use chrono::NaiveTime;
    use concierge_core::Schedule;
    use ensemblr_lang::Language;

    use super::{clock_time, nine, schedule_words, weekday, without_minutes};

    /// `cron` in words.
    fn said(cron: &str) -> String {
        schedule_words(&Schedule::new(cron).parse().unwrap())
    }

    /// The system's time for `hour`:`minute`.
    fn at(hour: u32, minute: u32) -> String {
        clock_time(NaiveTime::from_hms_opt(hour, minute, 0).unwrap())
    }

    #[test]
    fn each_shape_has_its_words() {
        let _serial = ensemblr_lang::serial();
        ensemblr_lang::set(Language::English);
        let nine = at(9, 0);
        let table = [
            ("* * * * *", "Every minute".to_owned()),
            ("*/15 * * * *", "Every 15 minutes".to_owned()),
            ("0 * * * *", "Every hour on the hour".to_owned()),
            ("5 * * * *", "Every hour at :05".to_owned()),
            ("0 */2 * * *", "Every 2 hours on the hour".to_owned()),
            ("0 9 * * *", format!("Every day at {nine}")),
            ("0 9 * * 1-5", format!("Every weekday at {nine}")),
            ("0 9 * * MON", format!("Every Monday at {nine}")),
            (
                "0 9 * * mon,fri",
                format!("Every Monday and Friday at {nine}"),
            ),
            (
                "0 9,17 * * *",
                format!("Every day at {} and {}", nine, at(17, 0)),
            ),
            ("0 9 1 * *", format!("Every month on day 1 at {nine}")),
            ("0 9 1 1 *", format!("Every year on 1 January at {nine}")),
            ("0 12 L * *", "Custom schedule: 0 12 L * *".to_owned()),
        ];
        for (cron, expected) in table {
            assert_eq!(said(cron), expected, "{cron:?}");
        }
    }

    #[test]
    fn every_language_words_every_weekday_and_month() {
        let _serial = ensemblr_lang::serial();
        for language in Language::ALL {
            ensemblr_lang::set(language);
            let days: Vec<String> = (0..7).map(weekday).collect();
            let months: Vec<String> = (1..=12)
                .map(|month| said(&format!("0 9 1 {month} *")))
                .collect();
            let mut unique_days = days.clone();
            unique_days.sort();
            unique_days.dedup();
            let mut unique_months = months.clone();
            unique_months.sort();
            unique_months.dedup();
            assert_eq!(unique_days.len(), 7, "{language:?}: {days:?}");
            assert_eq!(unique_months.len(), 12, "{language:?}: {months:?}");
            if language == Language::Russian {
                assert!(days.iter().all(|day| !day.contains("Monday")), "{days:?}");
                assert!(months.iter().all(|line| !line.contains("January")));
            }
        }
        ensemblr_lang::set(Language::English);
    }

    #[test]
    fn the_hour_drops_its_minutes() {
        assert_eq!(without_minutes("14:00"), "14");
        assert_eq!(without_minutes("2:00 PM"), "2 PM");
        assert_eq!(without_minutes("14.00"), "14");
        assert_eq!(without_minutes("00:00"), "00");
        assert_eq!(without_minutes("14 h 00"), "14 h 00");
    }

    #[test]
    fn nine_is_the_systems_nine() {
        assert_eq!(nine(), at(9, 0));
    }
}
