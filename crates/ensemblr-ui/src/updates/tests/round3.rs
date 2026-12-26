//! Update feedback while the daemon's current state is being refreshed.

use std::sync::{Arc, mpsc};

use tokio::sync::Semaphore;

use super::super::RequestFailure;
use super::*;

#[derive(Debug, Clone)]
pub(super) struct WatchGate {
    permits: Arc<Semaphore>,
    opened: mpsc::Sender<()>,
}

impl WatchGate {
    /// Reports that the fixture watch opened and waits for the test to answer it.
    pub(super) async fn wait(&self) -> Result<(), RequestFailure> {
        self.opened.send(()).unwrap();
        self.permits
            .acquire()
            .await
            .map_err(|_| RequestFailure::Disconnected)?
            .forget();
        Ok(())
    }
}

/// Connects `controls` to `endpoint` on `runtime`, driven by the test
/// context `cx`, letting only its initial watch answer. Returns the semaphore
/// a permit added to which lets one more watch answer, and the receiver that
/// gets a message as each watch opens.
fn delay_refresh(
    controls: &gpui::Entity<super::super::Updates<Fake>>,
    mut endpoint: Fake,
    runtime: &tokio::runtime::Runtime,
    cx: &mut gpui::TestAppContext,
) -> (Arc<Semaphore>, mpsc::Receiver<()>) {
    let (opened, watches) = mpsc::channel();
    let permits = Arc::new(Semaphore::new(1));
    endpoint.watch_gate = Some(WatchGate {
        permits: permits.clone(),
        opened,
    });
    let io = ensemblr_runtime::Io::new(runtime.handle().clone());
    controls.update(cx, |c, cx| c.connect(endpoint, io, cx));
    watches.recv_timeout(PATIENCE).unwrap();
    wait(cx, |cx| {
        controls.read_with(cx, |c, _| c.available_restart().is_some())
    });
    (permits, watches)
}

/// Requests a restart or turns updates off in `window`, then waits for the new watch.
fn request_refresh(
    controls: &gpui::Entity<super::super::Updates<Fake>>,
    window: &mut gpui::VisualTestContext,
    restart: bool,
    watches: &mpsc::Receiver<()>,
) {
    window.update(|window, cx| {
        controls.update(cx, |c, cx| {
            if restart {
                c.restart("4.0".into(), window.window_handle(), cx);
            } else {
                c.set_automatic(false, cx);
            }
        });
    });
    wait(window, |_| match watches.try_recv() {
        Ok(()) => true,
        Err(mpsc::TryRecvError::Empty) => false,
        Err(mpsc::TryRecvError::Disconnected) => panic!("fixture watch ended"),
    });
}

/// A refusal or a saved switch keeps update actions disabled until the refresh answers.
#[gpui::test]
fn actions_wait_for_the_post_request_snapshot(cx: &mut gpui::TestAppContext) {
    for (refused, refresh_fails) in [
        (Some(UpdateRestart::Stale), false),
        (Some(UpdateRestart::Unavailable), false),
        (
            Some(UpdateRestart::Failed {
                reason: "self-check".into(),
            }),
            false,
        ),
        (None, false),
        (None, true),
    ] {
        let (controls, _calls, runtime, mut endpoint) = connected(false, cx);
        let has_restart = refused.is_some();
        let failed_install = matches!(refused, Some(UpdateRestart::Failed { .. }));
        endpoint.refused = refused;
        let (permits, watches) = delay_refresh(&controls, endpoint, &runtime, cx);
        let (_, window) = cx.add_window_view(|_, _| Settings(controls.clone()));
        request_refresh(&controls, window, has_restart, &watches);
        if failed_install {
            assert!(controls.read_with(window, |c, _| c.model().snapshot().is_none()));
            assert_eq!(
                controls
                    .read_with(window, |c, _| feedback(c.model()))
                    .as_deref(),
                Some("Version 4.0 couldn't be installed.")
            );
        } else {
            assert!(controls.read_with(window, |c, _| c.model().busy()));
        }
        assert!(!controls.read_with(window, |c, _| c.model().restart_pending()));
        assert!(controls.read_with(window, |c, _| c.available_restart().is_none()));
        if refresh_fails {
            permits.close();
        } else {
            permits.add_permits(1);
        }
        wait(window, |cx| {
            controls.read_with(cx, |c, _| {
                !c.model().busy()
                    && c.model().automatic() == (!refresh_fails).then_some(has_restart)
            })
        });
    }
}

/// A disconnect and disabled updates only show the failed version.
#[gpui::test]
fn no_retry_advice_without_a_current_install_disposition() {
    let mut model = Model::default();
    model.replace(ready("4.0"));
    let id = model.begin_restart("4.0", None).unwrap();
    model.restart_answer(
        id,
        "4.0",
        Ok(UpdateRestart::Failed {
            reason: "self-check".into(),
        }),
    );
    let message = "Version 4.0 couldn't be installed.";
    model.disconnect();
    assert!(model.snapshot().is_none());
    assert_eq!(feedback(&model).as_deref(), Some(message));
    model.replace(UpdateSnapshot {
        automatic_updates: false,
        ..ready("4.0")
    });
    assert_eq!(feedback(&model).as_deref(), Some(message));
}

/// An independently changed preference or a reconnect clears a failed save.
#[gpui::test]
fn a_save_error_lasts_until_the_preference_changes_or_the_link_drops(
    cx: &mut gpui::TestAppContext,
) {
    for lost_reply in [false, true] {
        let (controls, calls, runtime, mut endpoint) = connected(false, cx);
        endpoint.save = if lost_reply {
            PreferenceSave::Disconnected
        } else {
            PreferenceSave::Refused
        };
        let io = ensemblr_runtime::Io::new(runtime.handle().clone());
        controls.update(cx, |c, cx| c.connect(endpoint.clone(), io.clone(), cx));
        wait(cx, |cx| {
            controls.read_with(cx, |c, _| c.available_restart().is_some())
        });
        controls.update(cx, |c, cx| c.set_automatic(false, cx));
        assert_eq!(calls.recv_timeout(PATIENCE).unwrap(), Call::Mode(false));
        wait(cx, |cx| controls.read_with(cx, |c, _| !c.model().busy()));
        if lost_reply {
            assert!(controls.read_with(cx, |c, _| c.model().preference_feedback().is_none()));
            controls.update(cx, super::super::Updates::disconnect);
            assert!(controls.read_with(cx, |c, _| c.model().preference_feedback().is_none()));
            endpoint
                .snapshot
                .send_modify(|s| s.automatic_updates = false);
            controls.update(cx, |c, cx| c.connect(endpoint, io, cx));
        } else {
            assert!(controls.read_with(cx, |c, _| c.model().preference_feedback().is_some()));
            endpoint
                .snapshot
                .send_replace(release(UpdateState::Checking));
            wait(cx, |cx| {
                controls.read_with(cx, |c, _| {
                    c.model().snapshot().unwrap().state == UpdateState::Checking
                })
            });
            assert!(controls.read_with(cx, |c, _| c.model().preference_feedback().is_some()));
            endpoint
                .snapshot
                .send_modify(|s| s.automatic_updates = false);
        }
        wait(cx, |cx| {
            controls.read_with(cx, |c, _| c.model().automatic() == Some(false))
        });
        assert!(controls.read_with(cx, |c, _| c.model().preference_feedback().is_none()));
    }
}
