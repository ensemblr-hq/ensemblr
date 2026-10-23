//! Whether an Automation's Trigger is armed, and when a schedule fires next.
//!
//! The trigger engine publishes what it knows on the [`TriggerBoard`]; the
//! list and the editor read it from there. An Automation the engine hasn't
//! seen yet gets [`trigger_state`], what is known without it.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use chrono::{Local, Utc};
use concierge_core::{AutomationId, TaskId, Trigger};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use super::clock::to_millis;
use super::schedule::{next_after, parse_cron};

/// How long saving an Automation waits for the trigger engine to take the
/// change in. Past it the save still succeeds; the engine catches up.
const RELOAD_PATIENCE: Duration = Duration::from_secs(5);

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

/// What the trigger engine is asked to do.
#[derive(Debug)]
pub(super) enum Command {
    /// Read every Automation again, then answer.
    Reload {
        /// The Automation a save wrote, whose stored checkpoint is the
        /// save's. `None` for a delete.
        saved: Option<AutomationId>,
        answer: oneshot::Sender<()>,
    },
    /// A Run of this Automation started, whatever started it.
    Started(AutomationId),
}

/// The trigger engine's live view of every Automation, and the way to tell
/// it that one changed.
#[derive(Debug, Default)]
pub(crate) struct TriggerBoard {
    states: Mutex<HashMap<AutomationId, TriggerState>>,
    /// The Task of each Automation's newest Run, however the Run started.
    newest: Mutex<HashMap<AutomationId, TaskId>>,
    engine: OnceLock<mpsc::UnboundedSender<Command>>,
}

impl TriggerBoard {
    /// Notes that a Run of `automation` started, with `task`: by a Trigger,
    /// by hand or from the terminal. The engine needs it to tell a Run's own
    /// writes into a watched Folder from the user's.
    pub(crate) fn run_started(&self, automation: AutomationId, task: TaskId) {
        lock(&self.newest).insert(automation, task);
        if let Some(engine) = self.engine.get() {
            // The engine has stopped with the daemon.
            let _stopped = engine.send(Command::Started(automation));
        }
    }

    /// The Task of `automation`'s newest Run since the daemon started.
    pub(super) fn newest_task(&self, automation: AutomationId) -> Option<TaskId> {
        lock(&self.newest).get(&automation).copied()
    }

    /// The engine's state of `automation`, or `None` if it hasn't seen it.
    pub(crate) fn state(&self, automation: AutomationId) -> Option<TriggerState> {
        lock(&self.states).get(&automation).cloned()
    }

    /// Replaces every state with `states`.
    pub(super) fn publish(&self, states: HashMap<AutomationId, TriggerState>) {
        *lock(&self.states) = states;
    }

    /// Connects the board to the engine that takes its commands.
    pub(super) fn connect(&self, engine: mpsc::UnboundedSender<Command>) {
        if self.engine.set(engine).is_err() {
            tracing::error!("a second trigger engine tried to connect");
        }
    }

    /// Tells the engine the Automations changed and waits until it has read
    /// them, so what the save answers is already armed. `saved` is the
    /// Automation a save just wrote, if any. Without an engine it does
    /// nothing.
    pub(crate) async fn reload(&self, saved: Option<AutomationId>) {
        let Some(engine) = self.engine.get() else {
            return;
        };
        let (answer, answered) = oneshot::channel();
        if engine.send(Command::Reload { saved, answer }).is_err() {
            // The engine has stopped with the daemon.
            return;
        }
        if timeout(RELOAD_PATIENCE, answered).await.is_err() {
            tracing::warn!("the trigger engine didn't take a change in time");
        }
    }
}

/// The state of `trigger` without the trigger engine: only the terminal
/// command is armed, since it needs nothing watching. A schedule's next run
/// is the next time its expression matches in local time.
pub(crate) fn trigger_state(trigger: &Trigger) -> TriggerState {
    match trigger {
        Trigger::Schedule(schedule) => match parse_cron(schedule.cron()) {
            Ok(cron) => TriggerState {
                armed: false,
                problem: None,
                next_run: next_after(&cron, Utc::now(), &Local).map(to_millis),
            },
            Err(error) => unreadable_schedule(&error),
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

/// The state of a schedule whose cron expression can't be read.
pub(super) fn unreadable_schedule(error: &str) -> TriggerState {
    TriggerState {
        armed: false,
        problem: Some(format!("The schedule isn't a cron expression: {error}.")),
        next_run: None,
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use concierge_core::{Folder, Schedule, WebhookSecret};

    use super::*;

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

    #[test]
    fn the_board_answers_what_the_engine_published() {
        let board = TriggerBoard::default();
        let id = AutomationId::from_uuid(uuid::Uuid::now_v7());
        let armed = TriggerState {
            armed: true,
            problem: None,
            next_run: Some(5),
        };

        assert_eq!(board.state(id), None);
        board.publish(HashMap::from([(id, armed.clone())]));

        assert_eq!(board.state(id), Some(armed));
    }

    #[test]
    fn the_board_remembers_the_newest_run_whatever_started_it() {
        let board = TriggerBoard::default();
        let id = AutomationId::from_uuid(uuid::Uuid::now_v7());
        let (first, second) = (
            TaskId::from_uuid(uuid::Uuid::now_v7()),
            TaskId::from_uuid(uuid::Uuid::now_v7()),
        );

        assert_eq!(board.newest_task(id), None);
        board.run_started(id, first);
        board.run_started(id, second);

        assert_eq!(board.newest_task(id), Some(second));
    }

    #[tokio::test]
    async fn reloading_without_an_engine_returns_at_once() {
        TriggerBoard::default().reload(None).await;
    }
}
