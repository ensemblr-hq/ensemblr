//! The connect form against the daemon wire and a later account update.
use super::*;
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
use ensemblr_client::integrations::{IntegrationsInfo, KaneoAccountState, KeyringState};
use ensemblr_core::integrations::{IssueCapabilities, KaneoAccountId, Person};
use gpui::{TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::json;

/// Returns public fixture account data in `state`; no credential is retained.
fn account(state: KaneoAccountState) -> KaneoAccountInfo {
    KaneoAccountInfo {
        id: KaneoAccountId::from_uuid(uuid::Uuid::from_u128(30)),
        address: "https://cloud.kaneo.app".into(),
        api_address: "https://cloud.kaneo.app/api".into(),
        user: Person {
            id: "u30".into(),
            name: "Alex".into(),
        },
        instance_name: None,
        organizations: vec![],
        state,
        expires_at: None,
        capabilities: IssueCapabilities::default(),
    }
}

/// Returns an empty public integrations feed for the connect test.
fn info() -> IntegrationsInfo {
    IntegrationsInfo {
        kaneo: vec![],
        linear: vec![],
        infisical: vec![],
        keyring: KeyringState::Memory,
        linear_client_id: true,
        fleet: None,
    }
}

/// Draws the real window in `cx` and refreshes the probed control bounds.
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
}

/// Scrolls the Settings pane in `cx` to the Tracker accounts, as a wheel would.
fn accounts(cx: &mut VisualTestContext) {
    draw(cx);
    let pane = ensemblr_ui::probe::bounds("settings-pane").expect("Settings is rendered");
    cx.simulate_event(gpui::ScrollEvent {
        position: pane.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-10_000.))),
        ..Default::default()
    });
    draw(cx);
}

/// Returns the fake daemon's account and subscription answers for the keyboard flow.
fn daemon() -> FakeDaemon {
    FakeDaemon::start(|request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
            (Some("integrations"), Some("subscribe")) => {
                json!({"ok":{"type":"integrations","integrations":"info","info":info()}})
            }
            (Some("integrations"), Some("kaneo_connect")) => {
                json!({"ok":{"type":"integrations","integrations":"kaneo_signed_in","account":account(KaneoAccountState::Connected)}})
            }
            _ => done(),
        }
    })
}

/// Opens Settings for `app` in `cx`; returns a rooted window with the real controls.
fn settings<'a>(app: &Entity<AppState>, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
    cx.update(|cx| ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx));
    cx.update(|cx| {
        crate::state::prefs::Prefs::offline(app, cx);
        let config = crate::state::prefs::Prefs::get(cx)
            .expect("prefs exist")
            .config
            .clone();
        config.update(cx, |config, cx| {
            config.receive(
                crate::model::onboarding::testing::snapshot(Some("2026-12-20")),
                cx,
            );
        });
        app.update(cx, |app, cx| {
            app.show(
                crate::model::View::Settings(crate::model::settings::Route::to(
                    crate::model::settings::Pane::Integrations,
                )),
                cx,
            );
        });
    });
    let layout = cx.new(|_| crate::state::layout::Layout::in_memory());
    cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let main = cx.new(|cx| {
            crate::ui::main_window::MainWindow::new(app.clone(), layout, chrome, window, cx)
        });
        gpui_component::Root::new(main, window, cx)
    })
    .1
}

/// Verifies key connect then feed reconnect required.
/// Test context inputs drive the view; returns nothing.
#[gpui::test]
fn key_connect_then_feed_reconnect_required(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = daemon();
    let runtime = runtime::start().expect("runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.issues().info.is_some())
    });
    let window = settings(&app, cx);
    accounts(window);
    let connect = ensemblr_ui::probe::bounds("kaneo-connect").expect("Connect Kaneo is rendered");
    let before = window.update(|window, cx| window.focused(cx));
    window.simulate_click(connect.center(), gpui::Modifiers::none());
    draw(window);
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    window.simulate_keystrokes("tab tab enter");
    draw(window);
    assert!(
        window.update(gpui_component::WindowExt::has_active_dialog),
        "empty key must keep the dialog open"
    );
    assert_eq!(
        fake.requests("integrations")
            .iter()
            .filter(|request| request["integrations"] == "kaneo_connect")
            .count(),
        0
    );
    window.simulate_input("fake-test-key");
    window.simulate_keystrokes("enter");
    crate::ui::cutover::tests::settle(window, |cx| {
        app.read_with(cx, |app, _| {
            app.issues()
                .info
                .as_ref()
                .is_some_and(|info| info.kaneo.len() == 1)
        })
    });
    assert_eq!(
        app.read_with(window, |app, _| super::super::state(
            &app.issues().info.as_ref().expect("feed").kaneo[0]
        )),
        words::CONNECTED.get()
    );
    crate::ui::cutover::tests::settle(window, |cx| {
        !cx.update(gpui_component::WindowExt::has_active_dialog)
    });
    assert_eq!(
        window.update(|window, cx| window.focused(cx)),
        before,
        "success restores the Settings focus"
    );
    accounts(window);
    assert!(
        ensemblr_ui::probe::bounds("kaneo-account-row-00000000-0000-0000-0000-00000000001e")
            .is_some(),
        "the connected account row is rendered"
    );
    let changed = IntegrationsInfo {
        kaneo: vec![account(KaneoAccountState::ReconnectRequired)],
        ..info()
    };
    fake.integrations_changed(&serde_json::to_value(changed).expect("public info serializes"));
    crate::ui::cutover::tests::settle(window, |cx| {
        app.read_with(cx, |app, _| {
            app.issues().info.as_ref().is_some_and(|info| {
                info.kaneo
                    .first()
                    .is_some_and(|a| a.state == KaneoAccountState::ReconnectRequired)
            })
        })
    });
    assert_eq!(
        app.read_with(window, |app, _| super::super::state(
            &app.issues().info.as_ref().expect("feed").kaneo[0]
        )),
        words::RECONNECT_REQUIRED.get()
    );
    window.update(|window, cx| {
        let form = cx.new(|cx| Connect::new(app.clone(), None, window, cx));
        form.update(cx, |form, cx| {
            form.attempt = Some(ensemblr_core::integrations::SignInId::from_uuid(
                uuid::Uuid::from_u128(31),
            ));
            form.cancel(cx);
        });
    });
    crate::ui::cutover::tests::settle(window, |_| {
        fake.requests("integrations")
            .iter()
            .any(|request| request["integrations"] == "cancel_kaneo_sign_in")
    });
}

/// Delays the browser handoff until after Escape, optionally after its fade,
/// and checks cancellation by attempt id, browser state and the newer dialog.
fn late_browser_reply(after_fade: bool, cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (release, held) = std::sync::mpsc::channel();
    let held = std::sync::Mutex::new(held);
    let attempt = "00000000-0000-0000-0000-00000000001f";
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
            (Some("integrations"), Some("subscribe")) => {
                json!({"ok":{"type":"integrations","integrations":"info","info":info()}})
            }
            (Some("integrations"), Some("kaneo_sign_in")) => {
                held.lock()
                    .expect("handoff lock")
                    .recv()
                    .expect("release handoff");
                json!({"ok":{"type":"integrations","integrations":"sign_in_started","attempt":attempt,"url":"https://cloud.kaneo.app/authorize"}})
            }
            _ => done(),
        }
    });
    let runtime = runtime::start().expect("runtime");
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.issues().info.is_some())
    });
    let window = settings(&app, cx);
    window.update(|window, cx| {
        cx.set_reduce_motion(!after_fade);
        let form = cx.new(|cx| Connect::new(app.clone(), None, window, cx));
        form.update(cx, |form, _| form.browser = true);
        dialog::open(Size::Medium, &form, window, cx);
    });
    draw(window);
    window.update(dialog::submit);
    wait_until(window, |_| {
        fake.requests("integrations")
            .iter()
            .any(|r| r["integrations"] == "kaneo_sign_in")
    });
    window.simulate_keystrokes("escape");
    draw(window);
    if after_fade {
        window
            .executor()
            .advance_clock(std::time::Duration::from_secs(2));
        draw(window);
    }
    window.update(|window, cx| open(&app, None, window, cx));
    draw(window);
    release.send(()).expect("release start");
    wait_until(window, |_| {
        fake.requests("integrations")
            .iter()
            .any(|r| r["integrations"] == "cancel_kaneo_sign_in")
    });
    assert!(window.opened_url().is_none());
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    let cancellations: Vec<_> = fake
        .requests("integrations")
        .into_iter()
        .filter(|r| r["integrations"] == "cancel_kaneo_sign_in")
        .collect();
    assert_eq!(cancellations.len(), 1);
    assert_eq!(cancellations[0]["attempt"], attempt);
}

#[gpui::test]
fn a_browser_handoff_after_escape_is_canceled_during_the_fade(cx: &mut TestAppContext) {
    late_browser_reply(false, cx);
}

#[gpui::test]
fn a_browser_handoff_after_escape_is_canceled_after_the_fade(cx: &mut TestAppContext) {
    late_browser_reply(true, cx);
}

#[gpui::test]
fn leaving_an_opened_browser_attempt_is_expected_cancellation(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (release, held) = std::sync::mpsc::channel();
    let held = std::sync::Mutex::new(held);
    let fake = FakeDaemon::start(move |request| {
        match (request["type"].as_str(), request["integrations"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
            (Some("integrations"), Some("subscribe")) => {
                json!({"ok":{"type":"integrations","integrations":"info","info":info()}})
            }
            (Some("integrations"), Some("kaneo_sign_in")) => {
                json!({"ok":{"type":"integrations","integrations":"sign_in_started","attempt":"00000000-0000-0000-0000-00000000001f","url":"https://cloud.kaneo.app/authorize"}})
            }
            (Some("integrations"), Some("await_kaneo_sign_in")) => {
                held.lock()
                    .expect("await lock")
                    .recv()
                    .expect("release cancellation");
                json!({"err": ensemblr_client::Failure::Integrations(ensemblr_client::integrations::IntegrationsFailure::Tracker { tracker: ensemblr_client::integrations::TrackerProblem::PermissionDenied })})
            }
            _ => done(),
        }
    });
    let runtime = runtime::start().expect("runtime");
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.issues().info.is_some())
    });
    let window = settings(&app, cx);
    let form = window.update(|window, cx| {
        cx.set_reduce_motion(true);
        let form = cx.new(|cx| Connect::new(app.clone(), None, window, cx));
        form.update(cx, |form, _| form.browser = true);
        dialog::open(Size::Medium, &form, window, cx);
        form
    });
    draw(window);
    window.update(dialog::submit);
    wait_until(window, |_| {
        fake.requests("integrations")
            .iter()
            .any(|r| r["integrations"] == "await_kaneo_sign_in")
    });
    let changes = std::rc::Rc::new(std::cell::Cell::new(0));
    let sink = std::rc::Rc::clone(&changes);
    let _observed = window.update(|_, cx| cx.observe(&form, move |_, _| sink.set(sink.get() + 1)));
    window.simulate_keystrokes("escape");
    draw(window);
    changes.set(0);
    release.send(()).expect("release wait reply");
    wait_until(window, |_| changes.get() > 0);
    wait_until(window, |_| {
        fake.requests("integrations")
            .iter()
            .any(|r| r["integrations"] == "cancel_kaneo_sign_in")
    });
    draw(window);
    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        0
    );
    assert_eq!(
        fake.requests("integrations")
            .iter()
            .filter(|r| r["integrations"] == "cancel_kaneo_sign_in")
            .count(),
        1
    );
}
