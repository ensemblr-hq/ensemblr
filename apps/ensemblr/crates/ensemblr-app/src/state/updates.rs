//! The local daemon's connection to the shared update controls.

use ensemblr_client::{Client, ClientError, UpdateFeed, UpdateRestart, UpdateSnapshot};
use ensemblr_ui::updates::{RunningWork, UpdateEndpoint, UpdateSubscription, Updates};
use gpui::{App, AppContext as _, Context, Entity};

use crate::state::app::AppState;

/// A desktop update endpoint always built from this Machine's client.
#[derive(Clone)]
pub(crate) struct Local(Client);

struct LocalFeed(UpdateFeed);

impl UpdateSubscription for LocalFeed {
    /// Returns the initial local update snapshot.
    fn snapshot(&self) -> &UpdateSnapshot {
        self.0.snapshot()
    }

    /// Waits for the local daemon's next snapshot.
    async fn next(&mut self) -> Result<UpdateSnapshot, String> {
        self.0.next().await.map_err(update_error)
    }
}

impl UpdateEndpoint for Local {
    /// Opens the local daemon's update feed.
    async fn subscribe(&self) -> Result<impl UpdateSubscription, String> {
        self.0
            .subscribe_updates()
            .await
            .map(LocalFeed)
            .map_err(update_error)
    }

    /// Asks the local daemon to save the preference and reports any refusal.
    async fn set_automatic(&self, enabled: bool) -> Result<(), String> {
        self.0
            .set_automatic_updates(enabled)
            .await
            .map_err(update_error)
    }

    /// Asks the local daemon to install the shown version and returns its disposition.
    async fn restart(&self, version: String, force: bool) -> Result<UpdateRestart, String> {
        self.0
            .restart_update(version, force)
            .await
            .map_err(update_error)
    }

    /// Asks the local daemon to record the shown version for its next start.
    async fn defer(&self, version: String) -> Result<UpdateRestart, String> {
        self.0
            .defer_update(version)
            .await
            .map_err(update_error)
    }
}

/// Logs the raw update error and returns only supported user-facing client copy.
fn update_error(error: ClientError) -> String {
    tracing::debug!(%error, "local update request failed");
    if matches!(error, ClientError::AppImageCache { .. } | ClientError::Daemon(_)) {
        String::new()
    } else {
        crate::strings::failures::of(&error)
    }
}

/// This application's controller, shared by Main, Settings, and Quit.
pub(crate) type LocalUpdates = Updates<Local>;

impl AppState {
    /// The update controller, if the daemon has connected or a fixture seeded it.
    pub(crate) const fn updates(&self) -> Option<&Entity<LocalUpdates>> {
        self.updates.as_ref()
    }

    /// Connects the update controller to the fresh local connection.
    pub(crate) fn follow_updates(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.client().cloned() else {
            return;
        };
        let Some(io) = self.io.clone() else { return };
        let controls = self.updates.get_or_insert_with(|| cx.new(|_| controller()));
        controls.update(cx, |updates, cx| updates.connect(Local(client), io, cx));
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
            Updates::fixture(snapshot, RunningWork::Turns, ensemblr_ui::updates::confirm)
        }));
    }
}

/// Makes the local controller, whose accepted restart exits this app for the daemon to reopen.
fn controller() -> LocalUpdates {
    Updates::new(
        RunningWork::Turns,
        crate::app::quit::quit_now,
        ensemblr_ui::updates::confirm,
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use ensemblr_client::SocketDial;
    use gpui::TestAppContext;
    use serde_json::json;

    use super::*;
    use crate::runtime::{self, Io};
    use crate::state::app::tests::places;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

    /// Adding a remote Environment never starts an update subscription on it.
    #[gpui::test]
    fn update_watch_uses_only_this_machines_daemon(cx: &mut TestAppContext) {
        FakeDaemon::allow(cx);
        let local = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
            Some("updates") => {
                if !request["after"].is_null() {
                    std::thread::sleep(Duration::from_millis(20));
                }
                json!({"ok": {"type": "update_snapshot",
                    "policy": {"owner": "self_updating"}, "automatic_updates": true,
                    "state": {"state": "ready", "version": "4.0.1"}
                }})
            }
            _ => done(),
        });
        let remote = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
            _ => done(),
        });
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|cx| AppState::connect(&io, places(local.socket()), cx));
        let id = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(101));
        let dial = Arc::new(SocketDial {
            socket: remote.socket().to_owned(),
        });
        app.update(cx, |app, cx| app.add_dialed(id, "Other Machine", dial, cx));
        wait_until(cx, |cx| {
            !remote.requests("subscribe_workspaces").is_empty()
                && app.read_with(cx, |app, cx| {
                    app.updates()
                        .and_then(|updates| updates.read(cx).available_restart())
                        == Some("4.0.1")
                })
        });
        assert_eq!(remote.requests("updates"), [] as [serde_json::Value; 0]);
    }
}
