//! Whether an Automation's Trigger is armed, and when a schedule fires next.

use std::str::FromStr;

use chrono::Local;
use concierge_core::Trigger;
use croner::Cron;

/// What the daemon knows about an Automation's Trigger right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TriggerState {
    /// Whether the daemon watches for the Trigger.
    pub(crate) armed: bool,
    /// Why it isn't armed or can't fire.
    pub(crate) problem: Option<String>,
    /// When a schedule fires next, in milliseconds since the Unix epoch.
    pub(crate) next_run: Option<u64>,
}

/// Reads `expression` as a five-field cron expression, such as
/// `0 9 * * MON`.
pub(crate) fn parse_cron(expression: &str) -> Result<Cron, String> {
    Cron::from_str(expression.trim()).map_err(|error| error.to_string())
}

/// The state of `trigger`.
///
/// Until the trigger engine runs, only the terminal command is armed: it
/// needs nothing watching. A schedule's next run is the next time its
/// expression matches in local time, whether or not anything fires it.
pub(crate) fn trigger_state(trigger: &Trigger) -> TriggerState {
    match trigger {
        Trigger::Schedule(schedule) => match parse_cron(schedule.cron()) {
            Ok(cron) => TriggerState {
                armed: false,
                problem: None,
                next_run: next_run(&cron),
            },
            Err(error) => TriggerState {
                armed: false,
                problem: Some(format!("The schedule isn't a cron expression: {error}.")),
                next_run: None,
            },
        },
        Trigger::TerminalCommand => TriggerState {
            armed: true,
            problem: None,
            next_run: None,
        },
        Trigger::WatchedFolder(_) | Trigger::LocalWebhook(_) | Trigger::LoginOrWake => {
            TriggerState {
                armed: false,
                problem: None,
                next_run: None,
            }
        }
    }
}

fn next_run(cron: &Cron) -> Option<u64> {
    let next = cron.find_next_occurrence(&Local::now(), false).ok()?;
    u64::try_from(next.timestamp_millis()).ok()
}

#[cfg(test)]
mod tests {
    use concierge_core::{Folder, Schedule, WebhookSecret};

    use super::*;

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
    fn a_schedule_knows_when_it_fires_next() {
        let state = trigger_state(&Trigger::Schedule(Schedule::new("0 9 * * MON")));

        assert!(state.next_run.is_some());
        assert_eq!(state.problem, None);
    }

    #[test]
    fn a_schedule_nobody_can_read_says_so() {
        let state = trigger_state(&Trigger::Schedule(Schedule::new("sometimes")));

        assert!(!state.armed);
        assert!(
            state
                .problem
                .is_some_and(|problem| problem.contains("cron"))
        );
    }

    #[test]
    fn only_the_terminal_command_is_armed_before_the_trigger_engine() {
        let secret = WebhookSecret::new("k3Yq-9ZpL_x0AbCdEfGhIjKlMnOpQrSt").unwrap();
        let others = [
            Trigger::LoginOrWake,
            Trigger::LocalWebhook(secret),
            Trigger::WatchedFolder(Folder::new("/home/ada").unwrap()),
        ];

        assert!(trigger_state(&Trigger::TerminalCommand).armed);
        assert!(others.iter().all(|trigger| !trigger_state(trigger).armed));
    }
}
