//! What [`AppState`] does about a daemon of another version (ADR 0025): it
//! reads the daemon's version, and restarts the daemon when the user asks.

use std::process::Command;

use gpui::Context;

use super::AppState;
use crate::model::skew::{Restart, skew_notice};
use crate::model::status::Notice;

/// This app's version, which the daemon's is compared with.
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The systemd user unit that runs the daemon, in every way Concierge is
/// installed.
const SERVICE: &str = "concierge-daemon.service";

impl AppState {
    /// Asks which version the daemon is. It runs on every connect, since a
    /// restart may have brought up another build.
    pub(super) fn check_daemon_version(&mut self, cx: &mut Context<'_, Self>) {
        self.checking_version = self.read(
            "daemon version",
            |client| async move { client.daemon_version().await },
            |this| this.checking_version = None,
            |this, version, cx| {
                if let Some(version) = version {
                    this.daemon_version_checked(version, cx);
                }
            },
            cx,
        );
    }

    /// Takes in the version the daemon said it is.
    pub(crate) fn daemon_version_checked(&mut self, version: String, cx: &mut Context<'_, Self>) {
        self.daemon_version = Some(version);
        cx.notify();
    }

    /// Asks the daemon whether a restart is already pending, so a UI that
    /// connects while one waits shows it. It runs on every connect.
    fn check_restart_status(&mut self, cx: &mut Context<'_, Self>) {
        self.checking_restart = self.read(
            "pending restart",
            |client| async move { client.daemon_restart_status().await },
            |this| this.checking_restart = None,
            |this, status, cx| {
                if let Some(status) = status {
                    this.restart_status_checked(status, cx);
                }
            },
            cx,
        );
    }

    /// Takes in whether the daemon has a restart pending: `Some` with how
    /// many Tasks it waits for, zero when it is about to restart, or `None`.
    /// A request this UI is still making wins over the answer.
    pub(crate) fn restart_status_checked(
        &mut self,
        status: Option<u32>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.restart == Restart::Asking {
            return;
        }
        self.restart = match status {
            Some(0) => Restart::Restarting,
            Some(_) => Restart::Waiting,
            None => Restart::None,
        };
        cx.notify();
    }

    /// Asks the daemon to restart: once no Task is working, or `now`, which
    /// stops them (they continue with the next message).
    pub(crate) fn restart_daemon(&mut self, now: bool, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        self.restart = Restart::Asking;
        let asked = self.io.run(async move { client.restart_daemon(now).await });
        self.restarting = Some(cx.spawn(async move |this, cx| {
            let Some(asked) = asked.await else {
                return;
            };
            // The state is gone when the app is quitting.
            let _gone = this.update(cx, |this, cx| {
                this.restarting = None;
                this.restart_answered(asked.map_err(|error| error.to_string()), now, cx);
            });
        }));
        cx.notify();
    }

    /// Takes in the daemon's answer to a request to restart: how many Tasks
    /// it waits for, or why it couldn't be asked.
    pub(crate) fn restart_answered(
        &mut self,
        answer: Result<u32, String>,
        now: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.restart = match answer {
            Ok(0) => Restart::Restarting,
            Ok(_) if now => Restart::Restarting,
            Ok(_) => Restart::Waiting,
            Err(message) => Restart::Failed { message },
        };
        cx.notify();
    }

    /// Withdraws a restart that waits for Tasks to finish.
    pub(crate) fn cancel_restart(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let cancelled = self
            .io
            .run(async move { client.cancel_daemon_restart().await });
        self.restarting = Some(cx.spawn(async move |this, cx| {
            let Some(cancelled) = cancelled.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.restarting = None;
                this.restart = match cancelled {
                    Ok(()) => Restart::None,
                    Err(error) => Restart::Failed {
                        message: error.to_string(),
                    },
                };
                cx.notify();
            });
        }));
    }

    /// Restarts the daemon's systemd user unit, for a daemon too old to be
    /// asked to restart itself. Running Tasks stop; each continues with its
    /// next message. A failure shows as a failed request.
    pub(crate) fn restart_service(&mut self, cx: &mut Context<'_, Self>) {
        if self.restarting.is_some() {
            return;
        }
        let restarted = self.io.run(async {
            tokio::task::spawn_blocking(restart_unit)
                .await
                .map_err(|error| error.to_string())
                .and_then(|restarted| restarted)
        });
        self.restarting = Some(cx.spawn(async move |this, cx| {
            let Some(restarted) = restarted.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.restarting = None;
                match restarted {
                    // The daemon takes a moment to come up; connecting
                    // retries until it does.
                    Ok(()) => this.connect(cx),
                    Err(message) => {
                        tracing::warn!(%message, "couldn't restart the daemon's unit");
                        this.error =
                            Some(format!("Couldn't restart the Concierge daemon: {message}"));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// Where a restart the user asked for stands.
    pub(crate) const fn restart(&self) -> &Restart {
        &self.restart
    }

    /// Whether a request to restart the daemon, or its unit, is on its way.
    pub(crate) const fn is_restarting(&self) -> bool {
        self.restarting.is_some()
    }

    /// The version the daemon said it is, once it has.
    pub(crate) fn daemon_version(&self) -> Option<&str> {
        self.daemon_version.as_deref()
    }

    /// How many Tasks are working or waiting for an answer, archived ones
    /// included: the daemon waits for those too.
    pub(crate) fn busy_tasks(&self) -> usize {
        self.tasks
            .all()
            .filter(|task| task.status.is_busy())
            .count()
    }

    /// The notice about a daemon built from another version than this app,
    /// once the daemon answers.
    pub(super) fn skew_notice(&self) -> Option<Notice> {
        skew_notice(
            APP_VERSION,
            self.daemon_version.as_deref(),
            &self.restart,
            self.busy_tasks(),
        )
    }

    /// Forgets a restart and the daemon's version, as a daemon that came
    /// back may be another build, then asks it about both.
    pub(super) fn daemon_changed(&mut self, cx: &mut Context<'_, Self>) {
        self.restart = Restart::None;
        self.check_daemon_version(cx);
        self.check_restart_status(cx);
    }
}

/// `systemctl --user restart` on the daemon's unit.
fn restart_unit() -> Result<(), String> {
    let output = Command::new("systemctl")
        .args(["--user", "restart", SERVICE])
        .output()
        .map_err(|error| format!("systemctl didn't run: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said = said.trim();
    Err(if said.is_empty() {
        format!("systemctl failed: {}", output.status)
    } else {
        said.to_owned()
    })
}

#[cfg(test)]
mod tests {
    use concierge_client::{TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    use serde_json::json;

    use crate::model::skew::Restart;
    use crate::model::status::Remedy;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

    fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        (cx.new(|_| AppState::new(io)), runtime)
    }

    fn task(n: u8, status: TaskStatus) -> TaskInfo {
        TaskInfo {
            id: format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
                .parse::<TaskId>()
                .unwrap(),
            title: Some(format!("Task {n}")),
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            status,
            created: 0,
            last_activity: u64::from(n),
            place: i64::from(n),
        }
    }

    fn connected(app: &Entity<AppState>, cx: &mut TestAppContext, version: &str) {
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![
                    task(1, TaskStatus::Working),
                    task(2, TaskStatus::AwaitingApproval),
                    task(3, TaskStatus::Idle),
                ])),
                cx,
            );
            app.daemon_version_checked(version.to_owned(), cx);
        });
    }

    fn skew_titles(app: &Entity<AppState>, cx: &TestAppContext) -> Vec<String> {
        app.read_with(cx, |app, _| {
            app.notices()
                .into_iter()
                .map(|notice| notice.title)
                .collect()
        })
    }

    #[gpui::test]
    fn an_app_newer_than_its_daemon_offers_to_restart_it(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        connected(&app, cx, "0.0.1");

        app.read_with(cx, |app, _| {
            let notice = app.skew_notice().unwrap();
            assert_eq!(notice.remedy, Some(Remedy::RestartWhenIdle));
            assert_eq!(notice.also, Some(Remedy::RestartNow));
        });
    }

    #[gpui::test]
    fn a_daemon_of_the_same_version_says_nothing(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        connected(&app, cx, env!("CARGO_PKG_VERSION"));

        app.read_with(cx, |app, _| assert_eq!(app.skew_notice(), None));
    }

    #[gpui::test]
    fn a_restart_that_waits_counts_working_and_waiting_tasks(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        connected(&app, cx, "0.0.1");

        app.update(cx, |app, cx| app.restart_answered(Ok(2), false, cx));

        assert!(skew_titles(&app, cx).contains(&"Restarting once 2 Tasks finish…".to_owned()));
        // The count follows the Task list as Tasks finish.
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Changed(task(1, TaskStatus::Idle))),
                cx,
            );
        });
        assert!(skew_titles(&app, cx).contains(&"Restarting once 1 Task finishes…".to_owned()));
    }

    #[gpui::test]
    fn a_restart_that_waits_counts_archived_tasks_as_the_daemon_does(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        connected(&app, cx, "0.0.1");

        app.update(cx, |app, cx| {
            let archived = TaskInfo {
                archived: true,
                ..task(4, TaskStatus::Working)
            };
            app.receive(ListFeed::Event(TaskListEvent::Changed(archived)), cx);
            app.restart_answered(Ok(3), false, cx);
        });

        app.read_with(cx, |app, _| assert_eq!(app.busy_tasks(), 3));
        assert!(skew_titles(&app, cx).contains(&"Restarting once 3 Tasks finish…".to_owned()));
    }

    #[gpui::test]
    fn a_restart_now_shows_restarting_whatever_is_working(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        connected(&app, cx, "0.0.1");

        app.update(cx, |app, cx| app.restart_answered(Ok(0), true, cx));

        assert!(skew_titles(&app, cx).contains(&"Restarting the background service…".to_owned()));
    }

    #[gpui::test]
    fn a_failed_request_to_restart_can_be_made_again(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        connected(&app, cx, "0.0.1");

        app.update(cx, |app, cx| {
            app.restart_answered(Err("Lost the connection.".to_owned()), false, cx);
        });

        app.read_with(cx, |app, _| {
            let notice = app.skew_notice().unwrap();
            assert_eq!(notice.remedy, Some(Remedy::RestartWhenIdle));
            assert_eq!(notice.detail.as_deref(), Some("Lost the connection."));
        });
    }

    #[gpui::test]
    fn the_daemon_coming_back_forgets_the_restart(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        connected(&app, cx, "0.0.1");
        app.update(cx, |app, cx| app.restart_answered(Ok(2), false, cx));

        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
        });

        app.read_with(cx, |app, _| {
            assert_eq!(app.restart, Restart::None);
        });
    }

    #[gpui::test]
    fn a_ui_that_connects_while_a_restart_waits_shows_it(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("restart_status") => json!({"ok": {"type": "restarting", "waiting": 2}}),
            _ => refused("unsupported", "not in this test"),
        });
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));

        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: vec![task(1, TaskStatus::Working), task(2, TaskStatus::Working)],
                },
                cx,
            );
        });
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| app.restart == Restart::Waiting)
        });

        assert_eq!(fake.requests("restart_status").len(), 1);
        app.update(cx, |app, cx| {
            app.daemon_version_checked("0.0.1".to_owned(), cx);
        });
        assert!(skew_titles(&app, cx).contains(&"Restarting once 2 Tasks finish…".to_owned()));
    }

    #[gpui::test]
    fn the_daemons_restart_status_sets_what_the_ui_shows(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        for (status, shown) in [
            (Some(3), Restart::Waiting),
            (Some(0), Restart::Restarting),
            (None, Restart::None),
        ] {
            app.update(cx, |app, cx| app.restart_status_checked(status, cx));
            app.read_with(cx, |app, _| assert_eq!(app.restart, shown));
        }
    }

    #[gpui::test]
    fn a_restart_the_ui_is_asking_for_outranks_an_older_status(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        app.update(cx, |app, cx| {
            app.restart = Restart::Asking;
            app.restart_status_checked(None, cx);
        });

        app.read_with(cx, |app, _| assert_eq!(app.restart, Restart::Asking));
    }

    #[gpui::test]
    fn an_older_daemon_protocol_offers_to_restart_the_service(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);

        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Failed(concierge_client::ClientError::Incompatible {
                    daemon: 1,
                    reason: "Update whichever is older.".to_owned(),
                }),
                cx,
            );
        });

        app.read_with(cx, |app, _| {
            let notice = app.notices().remove(0);
            assert_eq!(notice.remedy, Some(Remedy::RestartService));
            assert_eq!(notice.also, Some(Remedy::Reconnect));
        });
    }
}
