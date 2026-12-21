//! What the editor's form says beside its fields as the user fills it in:
//! the errors it shows under each one, the schedule in words with its next
//! Run, and the line under the Approval mode row. Plain data; the editor's
//! state keeps a [`Shown`] and the view draws what these say.

use chrono::{DateTime, Datelike as _, Duration, TimeZone, Utc};
use concierge_core::{ApprovalMode, Schedule};
use ensemblr_ui::clock;

use super::words::{joined, schedule_words, weekday};
use super::{AutomationDraft, DraftError, relative};
use crate::model::defaults::APPROVAL_MODES;
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// A field of the form that can be wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Name,
    Prompt,
    Schedule,
    WatchedFolder,
    Machines,
}

impl Field {
    /// What the form calls it, with its article, as a sentence names it:
    /// "the Name".
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Name => tr("automations-field-name"),
            Self::Prompt => tr("automations-field-prompt"),
            Self::Schedule => tr("automations-field-schedule"),
            Self::WatchedFolder => tr("automations-field-watched-folder"),
            Self::Machines => tr("automations-field-machines"),
        }
    }
}

/// Which fields show their errors. A field shows its error once the user
/// has left it, and from then on as they type; every field shows its error
/// once they try to save. Until then a form that is still blank isn't
/// called wrong.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Shown {
    left: Vec<Field>,
    all: bool,
}

impl Shown {
    /// The user left `field`.
    pub(crate) fn leave(&mut self, field: Field) {
        if !self.left.contains(&field) {
            self.left.push(field);
        }
    }

    /// The user tried to save.
    pub(crate) const fn tried_saving(&mut self) {
        self.all = true;
    }

    /// Whether every field shows its error, as after a refused Save.
    pub(crate) const fn shows_all(&self) -> bool {
        self.all
    }

    fn shows(&self, field: Field) -> bool {
        self.all || self.left.contains(&field)
    }
}

/// The error `field` shows now, if any.
pub(crate) fn field_error(
    draft: &AutomationDraft,
    shown: &Shown,
    field: Field,
) -> Option<DraftError> {
    if !shown.shows(field) {
        return None;
    }
    draft
        .problems()
        .into_iter()
        .find(|problem| problem.field() == field)
}

/// What the form says over its fields when Save finds `problems`: the
/// fields to look at, as each one says what is wrong under it.
pub(crate) fn refusal(problems: &[DraftError]) -> Option<String> {
    let fields: Vec<String> = problems
        .iter()
        .map(|problem| problem.field().label().to_owned())
        .collect();
    if fields.is_empty() {
        return None;
    }
    let named = joined(&fields);
    Some(tr_with("automations-refusal", &[("fields", named.into())]))
}

/// What the Approval mode row says about `mode`, as Settings does.
pub(crate) fn approval_note(mode: ApprovalMode) -> &'static str {
    APPROVAL_MODES
        .iter()
        .find(|(known, _)| *known == mode)
        .map_or("", |(_, note)| note)
}

/// The schedule as the form shows it under the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScheduleLine {
    /// The schedule in words: "Every weekday at 09:00".
    pub(crate) words: String,
    /// When it next starts a Run: "Next Run tomorrow at 09:00, in 14 h."
    pub(crate) next: String,
    /// Whether `next` names a coming Run, rather than saying there is none.
    pub(crate) upcoming: bool,
}

/// What a disabled Automation's schedule says instead of its next Run.
pub(super) const TURNED_OFF: Msg = msg("automations-turned-off");

/// What a schedule that never matches again says.
const NEVER_AGAIN: Msg = msg("automations-never-again");

/// The line for `cron` at `now` on the wall clock of `zone`, read as the
/// daemon reads it, or `None` while it can't be read. `enabled` is
/// whether the Trigger starts Runs at all.
pub(crate) fn schedule_line<Tz: TimeZone>(
    cron: &str,
    enabled: bool,
    now: DateTime<Utc>,
    zone: &Tz,
) -> Option<ScheduleLine> {
    let schedule = Schedule::new(cron).parse().ok()?;
    let upcoming = if enabled {
        schedule.next_after(now, zone)
    } else {
        None
    };
    let next = match (enabled, upcoming) {
        (true, Some(next)) => next_run(next, now, zone),
        (true, None) => NEVER_AGAIN.to_string(),
        (false, _) => TURNED_OFF.to_string(),
    };
    Some(ScheduleLine {
        words: schedule_words(&schedule),
        next,
        upcoming: upcoming.is_some(),
    })
}

/// "Next Run tomorrow at 09:00, in 14 h."
fn next_run<Tz: TimeZone>(next: DateTime<Utc>, now: DateTime<Utc>, zone: &Tz) -> String {
    let millis = |at: DateTime<Utc>| u64::try_from(at.timestamp_millis()).unwrap_or_default();
    tr_with(
        "automations-next-run-in",
        &[
            ("when", when(next, now, zone).into()),
            ("span", relative(millis(next), millis(now)).into()),
        ],
    )
}

/// `at` as a person says it on the day `now` is: "today at 09:00",
/// "tomorrow at 09:00", "Monday at 09:00" within the week, then the
/// system's date.
fn when<Tz: TimeZone>(at: DateTime<Utc>, now: DateTime<Utc>, zone: &Tz) -> String {
    let at = at.with_timezone(zone).naive_local();
    let today = now.with_timezone(zone).naive_local().date();
    let time = clock::time(at);
    let day = at.date();
    if day == today {
        tr_with("automations-when-today", &[("time", time.into())])
    } else if Some(day) == today.checked_add_signed(Duration::days(1)) {
        tr_with("automations-when-tomorrow", &[("time", time.into())])
    } else if day > today && day - today < Duration::days(7) {
        day_at(
            weekday(u8::try_from(day.weekday().num_days_from_sunday()).unwrap_or_default()),
            &time,
        )
    } else {
        day_at(clock::date(day), &time)
    }
}

/// `day` and `time` as one phrase: "Monday at 09:00".
fn day_at(day: String, time: &str) -> String {
    tr_with(
        "automations-when-day",
        &[("day", day.into()), ("time", time.into())],
    )
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, FixedOffset, NaiveDate, TimeZone as _, Utc};
    use concierge_core::ApprovalMode;
    use ensemblr_ui::clock;

    use super::{Field, Shown, approval_note, field_error, refusal, schedule_line};
    use crate::model::automations::{AutomationDraft, DraftError, TriggerKind};
    use crate::model::defaults::APPROVAL_MODES;

    fn zurich() -> FixedOffset {
        FixedOffset::east_opt(2 * 3600).unwrap()
    }

    /// Saturday 10 October 2026 at `hour`:00 in Zurich.
    fn saturday(hour: u32) -> DateTime<Utc> {
        zurich()
            .with_ymd_and_hms(2026, 10, 10, hour, 0, 0)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn next(cron: &str, now: DateTime<Utc>) -> String {
        schedule_line(cron, true, now, &zurich()).unwrap().next
    }

    #[test]
    fn a_blank_form_says_nothing_until_a_field_is_left() {
        let draft = AutomationDraft::default();
        let mut shown = Shown::default();

        assert_eq!(field_error(&draft, &shown, Field::Name), None);

        shown.leave(Field::Name);
        assert_eq!(
            field_error(&draft, &shown, Field::Name),
            Some(DraftError::BlankName)
        );
        assert_eq!(field_error(&draft, &shown, Field::Prompt), None);
    }

    #[test]
    fn trying_to_save_shows_every_error_and_names_the_fields() {
        let draft = AutomationDraft {
            name: "Receipts".to_owned(),
            schedule: "0 9 * *".to_owned(),
            ..AutomationDraft::default()
        };
        let mut shown = Shown::default();
        shown.tried_saving();

        assert_eq!(
            field_error(&draft, &shown, Field::Prompt),
            Some(DraftError::BlankPrompt)
        );
        assert!(matches!(
            field_error(&draft, &shown, Field::Schedule),
            Some(DraftError::BadSchedule(_))
        ));
        assert_eq!(
            refusal(&draft.problems()).as_deref(),
            Some("Can't save yet. Check the Prompt and the Schedule.")
        );
        assert_eq!(refusal(&[]), None);
    }

    #[test]
    fn an_error_goes_once_the_field_is_right() {
        let mut shown = Shown::default();
        shown.leave(Field::Schedule);
        let typed = AutomationDraft {
            schedule: "0 9 * * MON".to_owned(),
            ..AutomationDraft::default()
        };

        assert_eq!(field_error(&typed, &shown, Field::Schedule), None);
    }

    #[test]
    fn a_trigger_that_isnt_chosen_has_no_error() {
        let mut shown = Shown::default();
        shown.tried_saving();
        let webhook = AutomationDraft {
            trigger: TriggerKind::LocalWebhook,
            schedule: "nonsense".to_owned(),
            ..AutomationDraft::default()
        };

        assert_eq!(field_error(&webhook, &shown, Field::Schedule), None);
        assert_eq!(field_error(&webhook, &shown, Field::WatchedFolder), None);
    }

    #[test]
    fn an_unreadable_schedule_says_why_in_the_editors_words() {
        let draft = AutomationDraft {
            schedule: "0 9 * *".to_owned(),
            ..AutomationDraft::default()
        };

        let error = draft
            .problems()
            .into_iter()
            .find(|problem| problem.field() == Field::Schedule)
            .unwrap();

        assert_eq!(
            error.to_string(),
            "Concierge can't read this schedule: it has 4 parts, not the five of minute, \
             hour, day of the month, month and weekday."
        );
    }

    /// The system's time for `hour`:00.
    fn at(hour: u32) -> String {
        clock::time(
            NaiveDate::from_ymd_opt(2026, 10, 12)
                .unwrap()
                .and_hms_opt(hour, 0, 0)
                .unwrap(),
        )
    }

    /// The system's date for `year`-`month`-`day`.
    fn on(year: i32, month: u32, day: u32) -> String {
        clock::date(NaiveDate::from_ymd_opt(year, month, day).unwrap())
    }

    #[test]
    fn the_schedule_says_in_words_when_it_runs_next() {
        let line = schedule_line("0 9 * * 1-5", true, saturday(12), &zurich()).unwrap();

        assert_eq!(line.words, format!("Every weekday at {}", at(9)));
        assert_eq!(line.next, format!("Next Run Monday at {}, in 2 d.", at(9)));
    }

    #[test]
    fn the_next_run_says_today_tomorrow_the_weekday_or_the_date() {
        assert_eq!(
            next("0 18 * * *", saturday(12)),
            format!("Next Run today at {}, in 6 h.", at(18))
        );
        assert_eq!(
            next("0 9 * * *", saturday(12)),
            format!("Next Run tomorrow at {}, in 21 h.", at(9))
        );
        assert_eq!(
            next("0 9 * * FRI", saturday(12)),
            format!("Next Run Friday at {}, in 6 d.", at(9))
        );
        assert_eq!(
            next("0 9 1 * *", saturday(12)),
            format!("Next Run {} at {}, in 22 d.", on(2026, 11, 1), at(9))
        );
        assert_eq!(
            next("0 9 1 1 *", saturday(12)),
            format!("Next Run {} at {}, in 83 d.", on(2027, 1, 1), at(9))
        );
    }

    #[test]
    fn a_turned_off_or_unreadable_schedule_has_no_next_run() {
        let off = schedule_line("0 9 * * *", false, saturday(12), &zurich()).unwrap();

        assert_eq!(off.words, format!("Every day at {}", at(9)));
        assert!(off.next.starts_with("Turned off"));
        assert_eq!(
            schedule_line("0 9 * *", true, saturday(12), &zurich()),
            None
        );
        assert_eq!(schedule_line("", true, saturday(12), &zurich()), None);
    }

    #[test]
    fn the_approval_mode_row_says_what_settings_says() {
        for (mode, note) in APPROVAL_MODES {
            assert_eq!(approval_note(mode), note);
        }
        assert!(approval_note(ApprovalMode::NeverAsk).starts_with("Doesn't stop to ask"));
    }
}
