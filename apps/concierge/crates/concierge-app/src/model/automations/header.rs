//! What the Automation screen's header says under the name: the Trigger in
//! words and when the next Run is, for the draft as the screen holds it.

use chrono::{DateTime, TimeZone, Utc};

use super::form::{TURNED_OFF, schedule_line};
use super::{AutomationDraft, TriggerKind, file_name};

/// What "Run now" says it does. From a Machine that isn't one of the
/// Automation's Run machines it asks `elsewhere`, the Machines that are, to
/// start the Run, which the daemon sends through the Sync server (ADR 0078,
/// 0092).
pub(crate) fn run_now_tooltip(dirty: bool, elsewhere: Option<&str>) -> String {
    match (elsewhere, dirty) {
        (Some(machines), _) => format!(
            "Asks {machines}, where this Automation runs, to start a Run of the saved Automation"
        ),
        (None, true) => {
            "Starts a Run of the saved Automation, without your unsaved changes".to_owned()
        }
        (None, false) => "Starts a Run now, without waiting for the Trigger".to_owned(),
    }
}

/// The header's line for `draft` at `now` on the wall clock of `zone`.
/// `enabled` is whether the Trigger starts Runs at all, and `command` the
/// terminal command that starts one.
pub(crate) fn trigger_line<Tz: TimeZone>(
    draft: &AutomationDraft,
    enabled: bool,
    command: &str,
    now: DateTime<Utc>,
    zone: &Tz,
) -> String {
    if draft.trigger == TriggerKind::Schedule {
        return match schedule_line(&draft.schedule, enabled, now, zone) {
            Some(line) => format!("{}. {}", line.words, line.next),
            None if draft.schedule.trim().is_empty() => "No schedule yet.".to_owned(),
            None => "Concierge can't read this schedule.".to_owned(),
        };
    }
    let when = match (draft.trigger, &draft.watched) {
        (TriggerKind::WatchedFolder, None) => return "No Folder to watch yet.".to_owned(),
        (TriggerKind::WatchedFolder, Some(folder)) => {
            format!("when something in {} changes", file_name(folder))
        }
        (TriggerKind::LocalWebhook, _) => "when its webhook is called".to_owned(),
        (TriggerKind::LoginOrWake, _) => "when you log in or wake the computer".to_owned(),
        (TriggerKind::TerminalCommand, _) => format!("when you run “{command}” in a terminal"),
        (TriggerKind::Schedule, _) => String::new(),
    };
    if enabled {
        format!("Next Run: {when}.")
    } else {
        format!("{}. {TURNED_OFF}", draft.trigger.label())
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, FixedOffset, TimeZone as _, Utc};

    use super::{run_now_tooltip, trigger_line};
    use crate::model::automations::{AutomationDraft, TriggerKind};

    fn zurich() -> FixedOffset {
        FixedOffset::east_opt(2 * 3600).unwrap()
    }

    /// Saturday 10 October 2026 at noon in Zurich.
    fn noon() -> DateTime<Utc> {
        zurich()
            .with_ymd_and_hms(2026, 10, 10, 12, 0, 0)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn line(draft: &AutomationDraft, enabled: bool) -> String {
        trigger_line(draft, enabled, "concierge run receipts", noon(), &zurich())
    }

    fn triggered(trigger: TriggerKind) -> AutomationDraft {
        AutomationDraft {
            trigger,
            ..AutomationDraft::default()
        }
    }

    #[test]
    fn a_schedule_says_itself_in_words_and_its_next_run_or_why_it_has_none() {
        for (schedule, enabled, said) in [
            (
                "0 9 * * 1-5",
                true,
                "Every weekday at 09:00. Next Run Monday at 09:00, in 2 d.",
            ),
            (
                "0 9 * * 1-5",
                false,
                "Every weekday at 09:00. Turned off, so no Run starts until you turn it on.",
            ),
            ("", true, "No schedule yet."),
            ("0 9 * *", true, "Concierge can't read this schedule."),
        ] {
            let draft = AutomationDraft {
                schedule: schedule.to_owned(),
                ..AutomationDraft::default()
            };
            assert_eq!(line(&draft, enabled), said, "for {schedule:?}");
        }
    }

    #[test]
    fn the_other_triggers_say_what_starts_the_next_run() {
        assert_eq!(
            line(&triggered(TriggerKind::LoginOrWake), true),
            "Next Run: when you log in or wake the computer."
        );
        assert_eq!(
            line(&triggered(TriggerKind::LocalWebhook), true),
            "Next Run: when its webhook is called."
        );
        assert_eq!(
            line(&triggered(TriggerKind::TerminalCommand), true),
            "Next Run: when you run “concierge run receipts” in a terminal."
        );
        let watching = AutomationDraft {
            watched: Some("/home/ada/Receipts".into()),
            ..triggered(TriggerKind::WatchedFolder)
        };
        assert_eq!(
            line(&watching, true),
            "Next Run: when something in Receipts changes."
        );
        assert_eq!(
            line(&triggered(TriggerKind::WatchedFolder), true),
            "No Folder to watch yet."
        );
    }

    #[test]
    fn run_now_on_a_machine_that_isnt_a_run_machine_asks_the_ones_that_are() {
        assert_eq!(
            run_now_tooltip(false, Some("desktop and laptop")),
            "Asks desktop and laptop, where this Automation runs, to start a Run of the saved \
             Automation"
        );
        assert_eq!(
            run_now_tooltip(true, None),
            "Starts a Run of the saved Automation, without your unsaved changes"
        );
        assert_eq!(
            run_now_tooltip(false, None),
            "Starts a Run now, without waiting for the Trigger"
        );
    }

    #[test]
    fn a_turned_off_trigger_says_nothing_starts_it() {
        assert_eq!(
            line(&triggered(TriggerKind::LoginOrWake), false),
            "Login or wake. Turned off, so no Run starts until you turn it on."
        );
    }
}
