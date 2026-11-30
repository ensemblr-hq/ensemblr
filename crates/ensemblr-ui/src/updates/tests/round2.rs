use super::*;
use gpui::AppContext as _;

/// Only the restart reply can finish the request after the summaries feed falls behind.
#[gpui::test]
fn lagging_summaries_do_not_finish_a_restart(cx: &mut gpui::TestAppContext) {
    let (controls, calls, runtime, mut endpoint) = connected(false, cx);
    let allow = std::sync::Arc::new(tokio::sync::Notify::new());
    endpoint.delayed_install = Some(allow.clone());
    endpoint.refused = Some(UpdateRestart::Unavailable);
    let io = ensemblr_runtime::Io::new(runtime.handle().clone());
    let replacement = endpoint.clone();
    controls.update(cx, |controls, cx| {
        controls.connect(endpoint, io.clone(), cx);
    });
    wait(cx, |cx| {
        controls.read_with(cx, |c, _| c.available_restart().is_some())
    });
    let (_, window) = cx.add_window_view(|_, _| Settings(controls.clone()));
    window.update(|window, cx| {
        controls.update(cx, |c, cx| {
            c.restart("4.0".into(), window.window_handle(), cx);
        });
    });
    assert_eq!(
        calls
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap(),
        Call::Install("4.0".into(), 0)
    );
    controls.update(window, super::super::Updates::disconnect);
    controls.update(window, |c, cx| c.connect(replacement, io, cx));
    assert!(controls.read_with(window, |c, _| c.model().restart_pending()));
    assert_eq!(window.read(|cx| cx.global::<ExitCount>().0), 0);
    allow.notify_one();
    wait(window, |cx| {
        controls.read_with(cx, |c, _| c.model().restart_feedback().is_some())
    });
    assert!(!controls.read_with(window, |c, _| c.model().restart_pending()));
    assert_eq!(window.read(|cx| cx.global::<ExitCount>().0), 0);
}

/// Installing followed by a count refusal keeps the existing approval dialog identity.
#[gpui::test]
fn installing_then_refused_keeps_one_question() {
    let mut model = Model::default();
    model.replace(ready("4.0"));
    let initial = model.begin_restart("4.0", None).unwrap();
    let approval = model
        .restart_answer(initial, "4.0", Ok(UpdateRestart::TurnsRunning { count: 2 }))
        .unwrap();
    let sent = model.begin_restart("4.0", Some(approval.id())).unwrap();
    model.replace(release(UpdateState::Installing));
    model.replace(ready("4.0"));
    let next = model
        .restart_answer(sent, "4.0", Ok(UpdateRestart::TurnsRunning { count: 3 }))
        .unwrap();
    assert_eq!(next.question(), approval.question());
    assert!(model.question(approval.question()).is_some());
}

/// Failed snapshots have the same neutral copy before and after dismissing an install result.
#[gpui::test]
fn failed_status_remains_neutral_after_install_failure() {
    let mut model = Model::default();
    model.replace(ready("4.0"));
    let id = model.begin_restart("4.0", None).unwrap();
    model.replace(release(UpdateState::Failed {
        reason: "self-check".into(),
    }));
    model.restart_answer(
        id,
        "4.0",
        Ok(UpdateRestart::Failed {
            reason: "self-check".into(),
        }),
    );
    assert_eq!(
        status(&model),
        "The last update attempt failed. The app is still on its current version."
    );
    assert!(feedback(&model).unwrap().contains("4.0"));
    model.replace(release(UpdateState::Failed {
        reason: "check timed out".into(),
    }));
    let before = status(&model);
    model.dismiss(model.notice().unwrap().1);
    assert_eq!(status(&model), before);
}

/// A new attempt clears the old result and a different Ready release carries no old retry advice.
#[gpui::test]
fn a_new_restart_supersedes_the_old_result() {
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
    model.replace(ready("4.1"));
    let message = feedback(&model).unwrap();
    assert!(message.contains("4.0"));
    assert!(!message.contains("retried"));
    assert!(model.begin_restart("4.1", None).is_some());
    assert!(model.restart_feedback().is_none());
}

/// An unsent restart, or a daemon crash after sending, leaves the window open and explains the result.
#[gpui::test]
fn a_closed_restart_connection_keeps_the_window_open(cx: &mut gpui::TestAppContext) {
    use std::{sync::Arc, time::Duration};
    for was_sent in [false, true] {
        let (controls, calls, runtime, mut endpoint) = connected(false, cx);
        let allow = Arc::new(tokio::sync::Notify::new());
        let watch_error = Arc::new(tokio::sync::Notify::new());
        endpoint.delayed_install = was_sent.then(|| allow.clone());
        endpoint.watch_error = was_sent.then(|| watch_error.clone());
        endpoint.restart_disconnects = true;
        let io = ensemblr_runtime::Io::new(runtime.handle().clone());
        controls.update(cx, |controls, cx| controls.connect(endpoint, io, cx));
        wait(cx, |cx| {
            controls.read_with(cx, |c, _| c.available_restart().is_some())
        });
        let (_, window) = cx.add_window_view(|_, _| Settings(controls.clone()));
        window.update(|window, cx| {
            controls.update(cx, |c, cx| {
                c.restart("4.0".into(), window.window_handle(), cx);
            });
        });
        if was_sent {
            assert_eq!(
                calls.recv_timeout(Duration::from_secs(1)).unwrap(),
                Call::Install("4.0".into(), 0)
            );
            watch_error.notify_one();
            wait(window, |cx| {
                controls.read_with(cx, |c, _| c.model().snapshot().is_none())
            });
            assert!(controls.read_with(window, |c, _| c.model().restart_pending()));
            allow.notify_one();
        }
        wait(window, |cx| {
            controls.read_with(cx, |c, _| c.model().restart_feedback().is_some())
        });
        let message = controls.read_with(window, |c, _| feedback(c.model()));
        let expected = if was_sent {
            "The restart couldn't be confirmed."
        } else {
            "Couldn't send the update request."
        };
        assert_eq!(message.unwrap().trim(), expected);
        assert_eq!(window.read(|cx| cx.global::<ExitCount>().0), 0);
        assert!(calls.try_recv().is_err());
    }
}

/// A failed switch save appears independently of the last restart refusal.
#[gpui::test]
fn a_save_error_survives_beside_restart_feedback(cx: &mut gpui::TestAppContext) {
    let (controls, calls, runtime, mut endpoint) = connected(false, cx);
    endpoint.refused = Some(UpdateRestart::Unavailable);
    endpoint.save_fails = true;
    let io = ensemblr_runtime::Io::new(runtime.handle().clone());
    controls.update(cx, |c, cx| c.connect(endpoint, io, cx));
    wait(cx, |cx| {
        controls.read_with(cx, |c, _| c.available_restart().is_some())
    });
    let (_, window) = cx.add_window_view(|_, _| Settings(controls.clone()));
    window.update(|window, cx| {
        controls.update(cx, |c, cx| {
            c.restart("4.0".into(), window.window_handle(), cx);
        });
    });
    wait(window, |cx| {
        controls.read_with(cx, |c, _| {
            c.model().restart_feedback().is_some() && !c.model().busy()
        })
    });
    controls.update(window, |c, cx| c.set_automatic(false, cx));
    wait(window, |cx| {
        controls.read_with(cx, |c, _| c.model().preference_feedback().is_some())
    });
    assert!(controls.read_with(window, |c, _| feedback(c.model()).is_some()));
    assert!(controls.read_with(window, |c, _| {
        super::super::copy::preference_feedback(c.model())
            .unwrap()
            .contains("Try again.")
    }));
    assert_eq!(
        calls.try_iter().collect::<Vec<_>>(),
        [Call::Install("4.0".into(), 0), Call::Mode(false)]
    );
}

/// A mouse-only reconfirmation works after its count grows, but a double-click cannot approve it.
#[gpui::test]
fn a_growing_count_needs_a_fresh_single_click(cx: &mut gpui::TestAppContext) {
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent};
    use std::{sync::atomic::Ordering, time::Duration};
    let (controls, calls, _runtime, endpoint) = connected(false, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| Settings(controls.clone()));
        gpui::base::Root::new(body, window, cx)
    });
    ask_to_install(window, &calls, "4.0");
    wait_for_confirmation(window);
    window.update(|window, cx| window.draw(cx).clear(cx));
    let first = window
        .debug_bounds("update-confirm-button-3")
        .unwrap()
        .center();
    endpoint.running.store(5, Ordering::Relaxed);
    window.simulate_click(first, Modifiers::none());
    assert_eq!(
        calls.recv_timeout(Duration::from_secs(1)).unwrap(),
        Call::Install("4.0".into(), 3)
    );
    wait(window, |cx| {
        controls.read_with(cx, |c, _| c.model().approves("4.0", 2))
    });
    window.executor().advance_clock(Duration::from_millis(33));
    window.run_until_parked();
    let position = window
        .debug_bounds("update-confirm-button-5")
        .unwrap()
        .center();
    let button = MouseButton::Left;
    let modifiers = Modifiers::none();
    window.simulate_event(MouseDownEvent {
        button,
        position,
        modifiers,
        click_count: 2,
        first_mouse: false,
    });
    window.simulate_event(MouseUpEvent {
        button,
        position,
        modifiers,
        click_count: 2,
    });
    assert!(calls.recv_timeout(Duration::from_millis(100)).is_err());
    window.simulate_click(position, modifiers);
    assert_eq!(
        calls.recv_timeout(Duration::from_secs(1)).unwrap(),
        Call::Install("4.0".into(), 5)
    );
}

/// An Accepted restart still releases the old instance if its summaries feed drops first.
#[gpui::test]
fn accepted_restart_releases_the_old_instance_after_the_connection_drops(
    cx: &mut gpui::TestAppContext,
) {
    let (model, _ignored, runtime, _endpoint) = connected(false, cx);
    let io = ensemblr_runtime::Io::new(runtime.handle().clone());
    let (calls, seen) = std::sync::mpsc::channel();
    let allow = std::sync::Arc::new(tokio::sync::Notify::new());
    let client = Fake {
        snapshot: tokio::sync::watch::Sender::new(ready("4.1")),
        calls,
        defer_waits: false,
        delayed_install: Some(allow.clone()),
        watch_error: None,
        watch_gate: None,
        restart_disconnects: false,
        save_fails: false,
        save_disconnects: false,
        running: std::sync::atomic::AtomicU32::new(0).into(),
        refused: None,
    };
    model.update(cx, |updates, cx| updates.connect(client, io, cx));
    wait(cx, |cx| {
        model.read_with(cx, |model, _| model.available_restart() == Some("4.1"))
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| Settings(model.clone()));
        gpui::base::Root::new(body, window, cx)
    });
    window.run_until_parked();
    let trigger = window
        .debug_bounds("updates-notice-restart")
        .unwrap()
        .center();
    window.simulate_click(trigger, gpui::Modifiers::none());
    assert_eq!(
        seen.recv_timeout(std::time::Duration::from_secs(1))
            .unwrap(),
        Call::Install("4.1".into(), 0)
    );
    model.update(window, super::super::Updates::disconnect);
    assert_eq!(
        model.read_with(window, |model, _| model
            .available_restart()
            .map(str::to_owned)),
        None
    );
    assert!(model.read_with(window, |c, _| c.model().restart_pending()));
    assert_eq!(window.read(|cx| cx.global::<ExitCount>().0), 0);
    allow.notify_one();
    wait(window, |cx| cx.read(|cx| cx.global::<ExitCount>().0 == 1));
    assert_eq!(window.read(|cx| cx.global::<ExitCount>().0), 1);
    assert!(seen.try_recv().is_err());
}
