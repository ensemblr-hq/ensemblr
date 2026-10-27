//! [`AppState`] starting the daemon through its service manager while
//! nothing answers on the socket, and stopping once it does (ADR 0064).

use std::future::Future;
use std::time::Duration;

use gpui::{Context, Task};

use super::AppState;
use crate::model::service::ServiceStart;
use crate::model::status::Connection;
use crate::service::Supervisor;

/// How long a dropped connection gets to come back by itself, as after a
/// restart the user asked for, before the app starts the daemon.
const GRACE: Duration = Duration::from_secs(10);

/// How long a daemon the app started gets to answer before the app asks
/// the service manager again.
const AGAIN: Duration = Duration::from_secs(15);

impl AppState {
    /// Starts the daemon through `supervisor` whenever nothing answers on
    /// its socket, and restarts it through `supervisor` when the user asks.
    pub(crate) fn supervise(&mut self, supervisor: Supervisor, cx: &mut Context<'_, Self>) {
        self.supervisor = Some(supervisor);
        self.tend_daemon(cx);
    }

    /// Keeps starting the daemon while it doesn't answer, and stops once it
    /// does. It runs whenever the connection changes.
    pub(super) fn tend_daemon(&mut self, cx: &mut Context<'_, Self>) {
        if self.supervisor.is_none() {
            return;
        }
        let wait = match self.connection {
            Connection::Unreachable { .. } => Duration::ZERO,
            Connection::Reconnecting => GRACE,
            Connection::Ready => {
                self.starting_daemon = None;
                self.service_start = ServiceStart::Idle;
                return;
            }
            // Something answers, or the user asked to connect again, which
            // starts over at once if nothing does.
            Connection::Connecting
            | Connection::Unanswered { .. }
            | Connection::Incompatible { .. }
            | Connection::Failed { .. } => {
                self.starting_daemon = None;
                return;
            }
        };
        if self.starting_daemon.is_none() {
            self.starting_daemon = Some(keep_starting(wait, cx));
        }
    }

    /// Asks the service manager to start the daemon, unless the app doesn't
    /// supervise it. The future resolves to the answer, or `None` when the
    /// runtime went away.
    fn start_daemon(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) -> Option<impl Future<Output = Option<Result<(), String>>> + use<>> {
        let supervisor = self.supervisor.clone()?;
        self.service_start = self.service_start.asking();
        cx.notify();
        Some(self.io.run(async move {
            tokio::task::spawn_blocking(move || supervisor.start())
                .await
                .map_err(|error| error.to_string())
                .and_then(|started| started)
        }))
    }

    /// Takes in the service manager's answer to starting the daemon.
    fn daemon_start_answered(&mut self, outcome: Result<(), String>, cx: &mut Context<'_, Self>) {
        match &outcome {
            Ok(()) => tracing::info!("started the daemon through its service manager"),
            Err(message) => tracing::warn!(%message, "couldn't start the daemon"),
        }
        self.service_start = self.service_start.answered(outcome);
        cx.notify();
    }

    /// Where the app stands in starting a daemon that doesn't answer.
    #[cfg(test)]
    pub(crate) const fn service_start(&self) -> &ServiceStart {
        &self.service_start
    }
}

/// Waits `wait`, then asks the service manager to start the daemon, and
/// again every [`AGAIN`] until the task is dropped: the daemon answered.
fn keep_starting(wait: Duration, cx: &Context<'_, AppState>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let mut wait = wait;
        loop {
            cx.background_executor().timer(wait).await;
            let Ok(Some(started)) = this.update(cx, AppState::start_daemon) else {
                return;
            };
            let Some(outcome) = started.await else {
                return;
            };
            let answered = this.update(cx, |this, cx| this.daemon_start_answered(outcome, cx));
            if answered.is_err() {
                return;
            }
            wait = AGAIN;
        }
    })
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use concierge_client::{ClientError, TaskListEvent};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    use super::{AGAIN, GRACE};
    use crate::model::service::ServiceStart;
    use crate::model::status::Connection;
    use crate::runtime::{self, Io};
    use crate::service::Supervisor;
    use crate::state::app::{AppState, ListFeed};
    use crate::state::fake_daemon::wait_until;

    /// An app whose service manager answers starts with `start` and counts
    /// them.
    fn supervised(
        cx: &mut TestAppContext,
        start: Result<(), String>,
    ) -> (Entity<AppState>, Arc<AtomicUsize>, Runtime) {
        // The service manager answers on the runtime's blocking threads,
        // which wake GPUI from outside the test executor.
        cx.executor().allow_parking();
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let starts = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&starts);
        let supervisor = Supervisor::fake(
            move || {
                counted.fetch_add(1, Ordering::SeqCst);
                start.clone()
            },
            || Ok(()),
        );
        app.update(cx, |app, cx| app.supervise(supervisor, cx));
        (app, starts, runtime)
    }

    fn unreachable() -> ListFeed {
        ListFeed::Failed(ClientError::Unreachable {
            socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
            source: io::Error::from(io::ErrorKind::NotFound),
        })
    }

    fn receive(app: &Entity<AppState>, cx: &mut TestAppContext, feed: ListFeed) {
        app.update(cx, |app, cx| app.receive(feed, cx));
    }

    fn start_is(app: &Entity<AppState>, cx: &mut TestAppContext, expected: &ServiceStart) {
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| app.service_start() == expected)
        });
    }

    fn connected(app: &Entity<AppState>, cx: &mut TestAppContext) {
        receive(
            app,
            cx,
            ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())),
        );
    }

    #[gpui::test]
    fn a_daemon_that_isnt_running_is_started_at_once(cx: &mut TestAppContext) {
        let (app, starts, _runtime) = supervised(cx, Ok(()));

        receive(&app, cx, unreachable());

        start_is(&app, cx, &ServiceStart::Started { times: 1 });
        assert_eq!(starts.load(Ordering::SeqCst), 1);
        let title = app.read_with(cx, |app, _| app.notices().remove(0).title);
        assert_eq!(title, "Starting the Concierge daemon…");
    }

    #[gpui::test]
    fn the_retries_that_keep_failing_dont_start_it_twice_at_once(cx: &mut TestAppContext) {
        let (app, starts, _runtime) = supervised(cx, Ok(()));

        receive(&app, cx, unreachable());
        receive(&app, cx, unreachable());
        start_is(&app, cx, &ServiceStart::Started { times: 1 });
        receive(&app, cx, unreachable());
        cx.run_until_parked();

        assert_eq!(starts.load(Ordering::SeqCst), 1);
    }

    #[gpui::test]
    fn a_daemon_that_still_doesnt_answer_is_started_again(cx: &mut TestAppContext) {
        let (app, starts, _runtime) = supervised(cx, Ok(()));
        receive(&app, cx, unreachable());
        start_is(&app, cx, &ServiceStart::Started { times: 1 });

        cx.executor().advance_clock(AGAIN);

        start_is(&app, cx, &ServiceStart::Started { times: 2 });
        assert_eq!(starts.load(Ordering::SeqCst), 2);
        let title = app.read_with(cx, |app, _| app.notices().remove(0).title);
        assert_eq!(title, "The Concierge daemon stops right after it starts.");
    }

    #[gpui::test]
    fn a_start_the_service_manager_refuses_says_why(cx: &mut TestAppContext) {
        let refusal = "Unit concierge-daemon.service not found.".to_owned();
        let (app, _starts, _runtime) = supervised(cx, Err(refusal.clone()));

        receive(&app, cx, unreachable());

        start_is(&app, cx, &ServiceStart::Failed { message: refusal });
        let notice = app.read_with(cx, |app, _| app.notices().remove(0));
        assert_eq!(notice.title, "Concierge couldn't start its daemon.");
    }

    #[gpui::test]
    fn a_daemon_that_answers_stops_the_starts(cx: &mut TestAppContext) {
        let (app, starts, _runtime) = supervised(cx, Ok(()));
        receive(&app, cx, unreachable());
        start_is(&app, cx, &ServiceStart::Started { times: 1 });

        connected(&app, cx);
        cx.executor().advance_clock(AGAIN * 4);
        cx.run_until_parked();

        assert_eq!(starts.load(Ordering::SeqCst), 1);
        app.read_with(cx, |app, _| {
            assert_eq!(app.service_start(), &ServiceStart::Idle);
        });
    }

    #[gpui::test]
    fn a_dropped_connection_gets_time_to_come_back_by_itself(cx: &mut TestAppContext) {
        let (app, starts, _runtime) = supervised(cx, Ok(()));
        connected(&app, cx);

        receive(&app, cx, ListFeed::Event(TaskListEvent::Disconnected));
        cx.executor().advance_clock(GRACE / 2);
        cx.run_until_parked();
        assert_eq!(starts.load(Ordering::SeqCst), 0);

        cx.executor().advance_clock(GRACE);
        start_is(&app, cx, &ServiceStart::Started { times: 1 });
    }

    #[gpui::test]
    fn trying_again_starts_the_daemon_again_at_once(cx: &mut TestAppContext) {
        let (app, starts, _runtime) = supervised(cx, Ok(()));
        receive(&app, cx, unreachable());
        start_is(&app, cx, &ServiceStart::Started { times: 1 });

        // What "Try again" does, without reaching for a real daemon.
        app.update(cx, |app, cx| {
            app.connection = Connection::Connecting;
            app.tend_daemon(cx);
        });
        receive(&app, cx, unreachable());

        start_is(&app, cx, &ServiceStart::Started { times: 2 });
        assert_eq!(starts.load(Ordering::SeqCst), 2);
    }

    #[gpui::test]
    fn an_app_that_doesnt_supervise_the_daemon_never_starts_it(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));

        receive(&app, cx, unreachable());
        cx.run_until_parked();

        app.read_with(cx, |app, _| {
            assert_eq!(app.service_start(), &ServiceStart::Idle);
            assert_eq!(
                app.notices()[0].title,
                "The Concierge daemon isn't running."
            );
        });
    }
}
