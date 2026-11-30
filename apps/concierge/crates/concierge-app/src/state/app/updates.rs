//! The local daemon's connection to the shared update controls.

use concierge_client::{Client, UpdateRestart, UpdateSnapshot};
use ensemblr_ui::updates::{RunningWork, UpdateEndpoint, Updates};
use gpui::{App, AppContext as _, Context, Entity};
use tokio::sync::mpsc::UnboundedSender;

use crate::state::app::AppState;

/// A desktop update endpoint always built from this Machine's client.
#[derive(Clone)]
pub(crate) struct Local(Client);

impl UpdateEndpoint for Local {
    /// Follows the local client's snapshots until the controller stops listening.
    async fn watch(self, send: UnboundedSender<Result<UpdateSnapshot, String>>) {
        let mut feed = match self.0.subscribe_updates().await {
            Ok(feed) => feed,
            Err(error) => {
                let _closed = send.send(Err(error.to_string()));
                return;
            }
        };
        let mut snapshot = Ok(feed.snapshot().clone());
        loop {
            let stopping = snapshot.is_err();
            if send.send(snapshot).is_err() || stopping {
                return;
            }
            snapshot = feed.next().await.map_err(|error| error.to_string());
        }
    }

    /// Asks the local daemon to save the preference and reports any refusal.
    async fn set_automatic(&self, enabled: bool) -> Result<(), String> {
        self.0
            .set_automatic_updates(enabled)
            .await
            .map_err(|error| error.to_string())
    }

    /// Asks the local daemon to install the shown version and returns its disposition.
    async fn restart(&self, version: String, force: bool) -> Result<UpdateRestart, String> {
        self.0
            .restart_update(version, force)
            .await
            .map_err(|error| error.to_string())
    }

    /// Asks the local daemon to record the shown version for its next start.
    async fn defer(&self, version: String) -> Result<UpdateRestart, String> {
        self.0
            .defer_update(version)
            .await
            .map_err(|error| error.to_string())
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
        let Some(client) = self.client.as_ref().cloned() else {
            return;
        };
        let io = self.io.clone();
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
    #[cfg(feature = "ui-snapshots")]
    pub(crate) fn preview_updates(&mut self, snapshot: UpdateSnapshot, cx: &mut Context<'_, Self>) {
        let controls = self.updates.get_or_insert_with(|| cx.new(|_| controller()));
        controls.update(cx, |updates, cx| updates.set_fixture(snapshot, cx));
        cx.notify();
    }
}

/// Makes the local controller, whose accepted restart exits this app for the daemon to reopen.
fn controller() -> LocalUpdates {
    Updates::new(RunningWork::TurnsAndWaitingMessages, |cx| cx.quit())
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
            app.receive(ListFeed::Event(TaskListEvent::Disconnected), cx)
        });
        assert!(ready(cx, None));
        changed.store(true, Ordering::Relaxed);
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx)
        });
        assert!(ready(cx, None));
        wait_until(cx, |cx| ready(cx, Some("4.0.2")));
    }
}
