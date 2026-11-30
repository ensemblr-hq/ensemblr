//! Closing and quitting (phase 7, Builder C; ADR 0105): closing the window
//! leaves the app in the tray, saying so the first time; Quit Ensemblr
//! (⌘Q) quits the app and leaves the daemon running; Stop all agents and
//! quit names how many Sessions it stops, asks, sends `Request::Stop`,
//! then quits.
//!
//! Explicit Quit defers a ready update, then leaves the daemon and agents running.

use std::time::Duration;

use gpui::{App, Window};
use gpui_component::button::ButtonVariant;

use super::notify::Notice;
use super::{Ensemblr, running_sessions, show_main};
use crate::strings::tray::{
    STOP_ALL_BODY, STOP_ALL_OK, quit_with_agents, still_running, stop_all_title,
};

const NOTICE_LIMIT: Duration = Duration::from_millis(250);

/// The Main window closed. With no tray to bring it back the app quits;
/// otherwise it stays, and says so the first time.
pub(super) fn window_closed(cx: &mut App) {
    let ensemblr = cx.global::<Ensemblr>();
    if ensemblr.quitting {
        return;
    }
    if ensemblr.tray_state.is_none() || ensemblr.tray_shown == Some(false) {
        quit(cx);
        return;
    }
    let layout = ensemblr.layout.clone();
    if layout.read(cx).saved().told_about_tray {
        return;
    }
    let (summary, body) = still_running(running_sessions(cx));
    post(summary, body, cx);
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.told_about_tray = true, cx);
    });
}

/// Defers any ready update before quitting Ensemblr and leaving its daemon running.
pub(super) fn quit(cx: &mut App) {
    defer_ready_update(quit_with_notice, cx);
}

/// Posts the running Sessions notice after deferral and gives it time to reach the server.
fn quit_with_notice(cx: &mut App) {
    let running = running_sessions(cx);
    if running > 0
        && let Some(notifier) = &cx.global::<Ensemblr>().notifier
    {
        let (summary, body) = quit_with_agents(running);
        let posted = notifier.post(Notice {
            summary,
            body,
            opens: None,
        });
        finish_quit_notice(posted, quit_now, cx);
    } else {
        quit_now(cx);
    }
}

/// Waits for `posted` or the notification deadline before calling `exit`.
fn finish_quit_notice(
    posted: impl Future<Output = ()> + 'static,
    exit: fn(&mut App),
    cx: &mut App,
) {
    let deadline = cx.background_executor().timer(NOTICE_LIMIT);
    cx.spawn(async move |cx| {
        let mut posted = std::pin::pin!(posted);
        let mut deadline = std::pin::pin!(deadline);
        std::future::poll_fn(|task_cx| {
            if posted.as_mut().poll(task_cx).is_ready()
                || deadline.as_mut().poll(task_cx).is_ready()
            {
                std::task::Poll::Ready(())
            } else {
                std::task::Poll::Pending
            }
        })
        .await;
        cx.update(exit);
    })
    .detach();
}

/// Defers an update before carrying out the chosen exit.
fn defer_ready_update(exit: fn(&mut App), cx: &mut App) {
    let controls = cx.global::<Ensemblr>().app.read(cx).updates().cloned();
    crate::state::updates::LocalUpdates::quit(controls.as_ref(), exit, cx);
}

/// Defers on native macOS Quit, within GPUI's shutdown deadline.
#[cfg(target_os = "macos")]
pub(super) fn dock_quit(cx: &mut App) -> impl Future<Output = ()> + use<> {
    let controls = cx.global::<Ensemblr>().app.read(cx).updates().cloned();
    let deferred = crate::state::updates::LocalUpdates::defer_for_quit(controls.as_ref(), cx);
    async move {
        if let Some(deferred) = deferred {
            deferred.await;
        }
    }
}

/// Quits, so the windows closing on the way say nothing.
pub(crate) fn quit_now(cx: &mut App) {
    cx.global_mut::<Ensemblr>().quitting = true;
    cx.quit();
}

/// Stop all agents and quit: asks first, in the Main window, naming how
/// many Sessions it stops.
pub(super) fn ask_to_stop_all(cx: &mut App) {
    let app = cx.global::<Ensemblr>().app.read(cx);
    let connected = app.client().is_some();
    // Only this Machine's daemon stops: another Machine's agents keep on.
    let running = app.own_store().running_sessions();
    let Some(main) = show_main(cx) else {
        return;
    };
    if !connected {
        // Only the daemon stops its agents: say so where the user looks.
        tracing::warn!("not connected to the daemon, so nothing can be stopped");
        let why = crate::strings::failures::of(&ensemblr_client::ClientError::Disconnected);
        crate::state::toast::error(main.into(), why, cx);
        return;
    }
    if let Err(error) = main.update(cx, |_, window, cx| confirm_stop_all(running, window, cx)) {
        tracing::warn!(%error, "couldn't ask before stopping every agent");
    }
}

/// Opens the question before stopping `running` Sessions and the daemon
/// in `window`; confirmed, it stops them and quits.
pub(crate) fn confirm_stop_all(running: u32, window: &mut Window, cx: &mut App) {
    ensemblr_ui::dialog::open_alert(
        ensemblr_ui::dialog::Size::Small,
        window,
        cx,
        move |alert, _, _| {
            alert
                .confirm()
                .title(stop_all_title(running))
                .description(STOP_ALL_BODY)
                .ok_text(STOP_ALL_OK)
                .ok_variant(ButtonVariant::Danger)
                .on_ok(|_, _, cx| {
                    cx.defer(stop_all_and_quit);
                    true
                })
        },
    );
}

/// Stops the daemon and every agent, then quits, whatever the daemon
/// answered.
fn stop_all_and_quit(cx: &mut App) {
    defer_ready_update(stop_daemon_and_quit, cx);
}

/// Stops the daemon after deferral and exits even if its stop request fails.
fn stop_daemon_and_quit(cx: &mut App) {
    let ensemblr = cx.global::<Ensemblr>();
    let Some(client) = ensemblr.app.read(cx).client().cloned() else {
        tracing::warn!("the daemon went away before it could be stopped");
        quit_now(cx);
        return;
    };
    let stopped = ensemblr.io.run(async move { client.stop().await });
    cx.spawn(async move |cx| {
        match stopped.await {
            Some(Ok(())) => tracing::info!("stopped the daemon and every agent"),
            Some(Err(error)) => tracing::warn!(%error, "the daemon didn't stop"),
            None => tracing::warn!("the request to stop the daemon was lost"),
        }
        cx.update(quit_now);
    })
    .detach();
}

/// Posts a notice that opens nothing; nothing waits for it.
fn post(summary: String, body: String, cx: &App) {
    if let Some(notifier) = &cx.global::<Ensemblr>().notifier {
        drop(notifier.post(Notice {
            summary,
            body,
            opens: None,
        }));
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::paths::Places;
    use ensemblr_desktop::login::OpenAtLogin;
    use gpui::{AppContext as _, TestAppContext};
    use serde_json::json;

    use super::*;
    use crate::model::tray::Shown;
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
    use crate::state::layout::Layout;

    /// Connects the app to `fake` and returns the runtime and temporary places it uses.
    fn app_fixture(
        fake: &FakeDaemon,
        cx: &mut TestAppContext,
    ) -> (
        gpui::Entity<AppState>,
        tokio::runtime::Runtime,
        tempfile::TempDir,
    ) {
        FakeDaemon::allow(cx);
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        let root = tempfile::tempdir().unwrap();
        let places = Places {
            socket: fake.socket().to_owned(),
            ..Places::under(root.path())
        };
        let app = cx.new(|cx| AppState::connect(&io, places, cx));
        let layout = cx.new(|_| Layout::in_memory());
        cx.update(|cx| {
            cx.set_global(Ensemblr {
                io: io.clone(),
                app: app.clone(),
                layout,
                main: None,
                tray_shown: None,
                tray_state: None,
                tray: Shown::default(),
                tray_key: None,
                notifier: None,
                needing: None,
                login: None,
                open_at_login: OpenAtLogin::NOTHING,
                quitting: false,
            });
        });
        wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
        (app, runtime, root)
    }

    /// Ordinary Quit keeps the local daemon running.
    #[gpui::test]
    fn quit_leaves_the_daemon_running(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
            _ => done(),
        });
        let (_app, _runtime, _root) = app_fixture(&fake, cx);
        cx.update(quit);
        cx.run_until_parked();
        assert_eq!(fake.requests("stop"), Vec::<serde_json::Value>::new());
    }

    struct QuitNotice {
        events: std::sync::mpsc::Sender<&'static str>,
        stalled: bool,
    }

    impl gpui::Global for QuitNotice {}

    /// Quit defers first, waits for a normal notice, and bounds a stalled notice.
    #[gpui::test]
    fn quit_waits_briefly_for_notification_after_deferral(cx: &mut TestAppContext) {
        for stalled in [false, true] {
            let (sent, heard) = std::sync::mpsc::channel();
            let wire = sent.clone();
            let fake = FakeDaemon::start(move |request| {
                match (request["type"].as_str(), request["action"].as_str()) {
                    (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
                    (Some("updates"), Some("watch")) => {
                        if !request["after"].is_null() {
                            std::thread::sleep(Duration::from_millis(20));
                        }
                        json!({"ok": {"type":"update_snapshot", "policy":{"owner":"self_updating"},
                            "automatic_updates":true, "state":{"state":"ready", "version":"4.0"}}})
                    }
                    (Some("updates"), Some("defer")) => {
                        wire.send("defer").unwrap();
                        json!({"ok": {"type":"update_restart", "result":"accepted"}})
                    }
                    _ => done(),
                }
            });
            let (app, _runtime, _root) = app_fixture(&fake, cx);
            wait_until(cx, |cx| {
                app.read_with(cx, |app, cx| {
                    app.updates()
                        .and_then(|updates| updates.read(cx).available_restart())
                        == Some("4.0")
                })
            });
            cx.update(|cx| {
                cx.set_global(QuitNotice {
                    events: sent,
                    stalled,
                });
                defer_ready_update(post_fixture_notice, cx);
            });
            let mut events = Vec::new();
            wait_until(cx, |_| {
                events.extend(heard.try_iter());
                events.contains(&"posting")
            });
            if stalled {
                assert_eq!(events, ["defer", "posting"]);
                cx.executor().advance_clock(NOTICE_LIMIT);
            }
            wait_until(cx, |_| {
                events.extend(heard.try_iter());
                events.contains(&"quit")
            });
            if stalled {
                assert_eq!(events, ["defer", "posting", "quit"]);
            } else {
                assert_eq!(events, ["defer", "posting", "posted", "quit"]);
            }
        }
    }

    /// Posts the fixture's notice for the production Quit wait.
    fn post_fixture_notice(cx: &mut App) {
        let QuitNotice { events, stalled } = cx.global::<QuitNotice>();
        let (events, stalled) = (events.clone(), *stalled);
        finish_quit_notice(
            async move {
                events.send("posting").unwrap();
                if stalled {
                    std::future::pending::<()>().await;
                }
                events.send("posted").unwrap();
            },
            |cx| cx.global::<QuitNotice>().events.send("quit").unwrap(),
            cx,
        );
    }

    /// Stopping the daemon waits for the ready update to be deferred first.
    #[gpui::test]
    fn stop_all_defers_the_update_before_stopping_the_daemon(cx: &mut TestAppContext) {
        let (sent, heard) = std::sync::mpsc::channel();
        let fake = FakeDaemon::start(move |request| {
            match (request["type"].as_str(), request["action"].as_str()) {
                (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
                (Some("updates"), Some("watch")) => {
                    if !request["after"].is_null() {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    json!({"ok": {"type":"update_snapshot", "policy":{"owner":"self_updating"},
                        "automatic_updates":true, "state":{"state":"ready", "version":"4.0"}}})
                }
                (Some("updates"), Some("defer")) => {
                    sent.send("defer").unwrap();
                    json!({"ok": {"type": "update_restart", "result": "accepted"}})
                }
                (Some("stop"), _) => {
                    sent.send("stop").unwrap();
                    done()
                }
                _ => done(),
            }
        });
        let (app, _runtime, _root) = app_fixture(&fake, cx);
        wait_until(cx, |cx| {
            app.read_with(cx, |app, cx| {
                app.updates()
                    .and_then(|updates| updates.read(cx).available_restart())
                    == Some("4.0")
            })
        });
        cx.update(stop_all_and_quit);
        wait_until(cx, |_| !fake.requests("stop").is_empty());
        assert_eq!(heard.try_iter().collect::<Vec<_>>(), ["defer", "stop"]);
    }
}
