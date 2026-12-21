//! What the Automation screen's header says under the name: the Trigger in
//! words and when the next Run is, for the draft as the screen holds it.

use chrono::{DateTime, TimeZone, Utc};

use super::form::{TURNED_OFF, schedule_line};
use super::{AutomationDraft, TriggerKind, file_name};
use crate::words::{tr, tr_with};

/// What "Run now" says it does. From a Machine that isn't one of the
/// Automation's Run machines it asks `elsewhere`, the Machines that are, to
/// start the Run, which the daemon sends through the Sync server (ADR 0078,
/// 0092).
pub(crate) fn run_now_tooltip(dirty: bool, elsewhere: Option<&str>) -> String {
    match (elsewhere, dirty) {
        (Some(machines), _) => tr_with(
            "automations-run-now-elsewhere",
            &[("machines", machines.into())],
        ),
        (None, true) => tr("automations-run-now-saved").to_owned(),
        (None, false) => tr("automations-run-now-plain").to_owned(),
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
            // The next Run alone: the schedule in words is under the
            // Settings tab's field, and the header is one short line.
            Some(line) if enabled && line.upcoming => line.next.trim_end_matches('.').to_owned(),
            Some(line) => tr_with(
                "automations-header-schedule",
                &[("words", line.words.into()), ("next", line.next.into())],
            ),
            None if draft.schedule.trim().is_empty() => {
                tr("automations-header-no-schedule").to_owned()
            }
            None => tr("automations-header-bad-schedule").to_owned(),
        };
    }
    if draft.trigger == TriggerKind::WatchedFolder && draft.watched.is_none() {
        return tr("automations-header-no-folder").to_owned();
    }
    if !enabled {
        return tr_with(
            "automations-header-off",
            &[
                ("kind", draft.trigger.label().into()),
                ("off", TURNED_OFF.into()),
            ],
        );
    }
    match (draft.trigger, &draft.watched) {
        (TriggerKind::WatchedFolder, Some(folder)) => tr_with(
            "automations-header-next-folder",
            &[("name", file_name(folder).into())],
        ),
        (TriggerKind::LocalWebhook, _) => tr("automations-header-next-webhook").to_owned(),
        (TriggerKind::LoginOrWake, _) => tr("automations-header-next-login").to_owned(),
        (TriggerKind::TerminalCommand, _) => tr_with(
            "automations-header-next-terminal",
            &[("command", command.into())],
        ),
        (TriggerKind::Schedule | TriggerKind::WatchedFolder, _) => String::new(),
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
    fn a_schedule_says_its_next_run_or_in_words_why_it_has_none() {
        let nine = crate::model::automations::words::nine();
        for (schedule, enabled, said) in [
            (
                "0 9 * * 1-5",
                true,
                format!("Next Run Monday at {nine}, in 2 d"),
            ),
            (
                "0 9 * * 1-5",
                false,
                format!(
                    "Every weekday at {nine}. Turned off, so no Run starts until you turn it on."
                ),
            ),
            ("", true, "No schedule yet.".to_owned()),
            (
                "0 9 * *",
                true,
                "Concierge can't read this schedule.".to_owned(),
            ),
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
            "Next Run: when you log in or wake the computer"
        );
        assert_eq!(
            line(&triggered(TriggerKind::LocalWebhook), true),
            "Next Run: when its webhook is called"
        );
        assert_eq!(
            line(&triggered(TriggerKind::TerminalCommand), true),
            "Next Run: when you run “concierge run receipts” in a terminal"
        );
        let watching = AutomationDraft {
            watched: Some("/home/ada/Receipts".into()),
            ..triggered(TriggerKind::WatchedFolder)
        };
        assert_eq!(
            line(&watching, true),
            "Next Run: when something in Receipts changes"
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
            "Start a Run on desktop and laptop"
        );
        assert_eq!(
            run_now_tooltip(true, None),
            "Start a Run of the saved version"
        );
        assert_eq!(
            run_now_tooltip(false, None),
            "Start a Run without waiting for the Trigger"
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
