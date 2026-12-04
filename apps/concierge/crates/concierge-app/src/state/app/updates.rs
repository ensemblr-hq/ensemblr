//! The local daemon's connection to the shared update controls.

use concierge_client::{Client, ClientError, UpdateFeed, UpdateRestart, UpdateSnapshot};
use ensemblr_ui::updates::{
    RequestFailure, RunningWork, UpdateEndpoint, UpdateSubscription, Updates,
};
use gpui::{App, AppContext as _, Context, Entity};
use std::sync::Arc;
use tokio::sync::OnceCell;

use crate::model::selection::Switch;
use crate::state::app::AppState;

/// A desktop update endpoint always built from this Machine's client.
#[derive(Clone)]
pub(crate) struct Local(Client, Arc<OnceCell<Client>>);

impl Local {
    /// Returns this desktop update session's pinned connection.
    async fn client(&self) -> Result<&Client, RequestFailure> {
        self.1
            .get_or_try_init(|| self.0.pin_update_connection())
            .await
            .map_err(|error| update_error(&error))
    }
}

struct LocalFeed(UpdateFeed);

impl UpdateSubscription for LocalFeed {
    /// Returns the initial local update snapshot.
    fn snapshot(&self) -> &UpdateSnapshot {
        self.0.snapshot()
    }

    /// Waits for the local daemon's next snapshot.
    async fn next(&mut self) -> Result<UpdateSnapshot, RequestFailure> {
        self.0.next().await.map_err(|error| update_error(&error))
    }
}

impl UpdateEndpoint for Local {
    /// Opens the local daemon's update feed.
    async fn subscribe(&self) -> Result<impl UpdateSubscription, RequestFailure> {
        self.client()
            .await?
            .subscribe_updates()
            .await
            .map(LocalFeed)
            .map_err(|error| update_error(&error))
    }

    /// Asks the local daemon to save the preference and reports any refusal.
    async fn set_automatic(&self, enabled: bool) -> Result<(), RequestFailure> {
        self.client()
            .await?
            .set_automatic_updates(enabled)
            .await
            .map_err(|error| update_error(&error))
    }

    /// Asks the local daemon to check now and returns the snapshot it left.
    async fn check(&self) -> Result<UpdateSnapshot, RequestFailure> {
        self.client()
            .await?
            .check_updates()
            .await
            .map_err(|error| update_error(&error))
    }

    /// Asks the local daemon to install the shown version and returns its disposition.
    async fn restart(
        &self,
        version: String,
        approved: u32,
    ) -> Result<UpdateRestart, RequestFailure> {
        self.client()
            .await?
            .restart_update(version, approved)
            .await
            .map_err(|error| update_error(&error))
    }

    /// Asks the local daemon to record the shown version for its next start.
    async fn defer(&self, version: String) -> Result<UpdateRestart, RequestFailure> {
        self.client()
            .await?
            .defer_update(version)
            .await
            .map_err(|error| update_error(&error))
    }
}

/// Logs a local update error and preserves whether the connection or the reply was lost.
fn update_error(error: &ClientError) -> RequestFailure {
    tracing::debug!(%error, "local update request failed");
    if matches!(error, ClientError::Disconnected) {
        return RequestFailure::Disconnected;
    }
    if matches!(error, ClientError::TimedOut { .. }) {
        return RequestFailure::Unconfirmed;
    }
    let message = if error.is_transient() && !matches!(error, ClientError::NotSent) {
        super::NOT_CONNECTED.to_string()
    } else {
        String::new()
    };
    RequestFailure::Failed(message)
}

/// This application's controller, shared by Main, Settings, and Quit.
pub(crate) type LocalUpdates = Updates<Local>;

impl AppState {
    /// Starts or queues the update restart through the unsaved Automation edits guard.
    pub(crate) fn restart_after_edits(
        &mut self,
        version: String,
        window: gpui::AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) {
        if self.before_leaving(Switch::Restart(version.clone(), window), cx) {
            self.continue_update_restart(version, window, cx);
        }
    }

    /// Starts the daemon request after the user resolved any unsaved edits.
    pub(super) fn continue_update_restart(
        &self,
        version: String,
        window: gpui::AnyWindowHandle,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(controls) = self.updates() {
            controls.update(cx, |updates, cx| {
                updates.request_restart(version, window, None, cx);
            });
        }
    }

    /// Whether this app's local restart request is waiting for an answer.
    pub(crate) fn update_restart_pending(&self, cx: &App) -> bool {
        self.updates()
            .is_some_and(|updates| updates.read(cx).model().restart_pending())
    }

    /// Whether a restart request or its confirmation is holding the Automation editor.
    pub(crate) fn update_restart_locked(&self, cx: &App) -> bool {
        self.updates()
            .is_some_and(|updates| updates.read(cx).model().restart_locked())
    }

    /// The update controller, if the daemon has connected or a fixture seeded it.
    pub(crate) const fn updates(&self) -> Option<&Entity<LocalUpdates>> {
        self.updates.as_ref()
    }

    /// Connects the update controller to the fresh local connection.
    pub(crate) fn follow_updates(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let io = self.io.clone();
        let controls = self.updates.get_or_insert_with(|| cx.new(|_| controller()));
        controls.update(cx, |updates, cx| {
            updates.connect(Local(client, Arc::default()), io, cx);
        });
    }

    /// Invalidates the update controls on loss of the local connection.
    pub(crate) fn disconnect_updates(&self, cx: &mut App) {
        if let Some(controls) = &self.updates {
            controls.update(cx, Updates::disconnect);
        }
    }

    /// Seeds General or the notice without a reachable daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn preview_updates(&mut self, snapshot: UpdateSnapshot, cx: &mut Context<'_, Self>) {
        self.updates = Some(cx.new(|_| {
            Updates::fixture(
                snapshot,
                RunningWork::TurnsAndWaitingMessages,
                ensemblr_ui::updates::confirm,
            )
        }));
    }
}

/// Makes the local controller, whose accepted restart exits this app for the daemon to reopen.
fn controller() -> LocalUpdates {
    Updates::new(
        RunningWork::TurnsAndWaitingMessages,
        |cx| cx.quit(),
        ensemblr_ui::updates::confirm,
    )
    .with_restart_guard(crate::app::guard_update_restart)
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    use std::time::Duration;

    use concierge_client::TaskListEvent;
    use gpui::TestAppContext;
    use serde_json::json;

    use crate::state::app::{ListFeed, tests::connected};
    use crate::state::fake_daemon::{FakeDaemon, done, wait_until};

    /// Choosing to keep editing sends no restart and leaves the Automation open.
    #[gpui::test]
    fn keeping_automation_edits_cancels_an_update_restart(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start_concurrent(|request| match request["action"].as_str() {
            Some("watch") => {
                if !request["after"].is_null() {
                    std::thread::sleep(Duration::from_millis(20));
                }
                json!({"ok":{"type":"update_snapshot", "policy":{"owner":"self_updating"},
                        "automatic_updates":true, "state":{"state":"ready", "version":"4.0.1"}}})
            }
            Some("restart") => json!({"ok":{"type":"update_restart", "result":"unavailable"}}),
            _ => done(),
        });
        let (app, _runtime) = connected(&fake, cx);
        wait_until(cx, |cx| {
            app.read_with(cx, |app, cx| {
                app.updates()
                    .is_some_and(|controls| controls.read(cx).available_restart() == Some("4.0.1"))
            })
        });
        let window = cx
            .add_empty_window()
            .update(|window, _| window.window_handle());
        app.update(cx, |app, cx| {
            app.start_new_automation(cx);
            app.set_unsaved_edits(true, cx);
            app.restart_after_edits("4.0.1".to_owned(), window, cx);
            assert!(app.is_asking_to_discard());
            app.keep_editing(cx);
            assert!(!app.is_asking_to_discard());
            assert_eq!(
                app.selection(),
                Some(crate::model::selection::Selection::NewAutomation(None))
            );
        });
        cx.run_until_parked();
        assert!(
            !fake
                .requests("updates")
                .iter()
                .any(|request| request["action"] == "restart")
        );
    }

    /// A Task-list reconnect clears the old ready version before the next update snapshot.
    #[gpui::test]
    fn resubscribing_replaces_the_local_updates_snapshot(cx: &mut TestAppContext) {
        let changed = Arc::new(AtomicBool::new(false));
        let current = changed.clone();
        let fake = FakeDaemon::start_concurrent(move |request| {
            if request["type"] != "updates" {
                return done();
            }
            if !request["after"].is_null() {
                std::thread::sleep(Duration::from_millis(30));
            }
            let version = if current.load(Ordering::Relaxed) {
                "4.0.2"
            } else {
                "4.0.1"
            };
            json!({"ok": {"type": "update_snapshot",
                "policy": {"owner": "self_updating"}, "automatic_updates": true,
                "state": {"state": "ready", "version": version}
            }})
        });
        let (app, _runtime) = connected(&fake, cx);
        let ready = |cx: &mut TestAppContext, expected| {
            app.read_with(cx, |app, cx| {
                app.updates()
                    .and_then(|updates| updates.read(cx).available_restart())
                    == expected
            })
        };
        wait_until(cx, |cx| ready(cx, Some("4.0.1")));
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Disconnected), cx);
        });
        assert!(ready(cx, None));
        changed.store(true, Ordering::Relaxed);
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
        });
        assert!(ready(cx, None));
        wait_until(cx, |cx| ready(cx, Some("4.0.2")));
    }
}
