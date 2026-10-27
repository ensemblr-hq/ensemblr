use concierge_client::TaskListEvent;
use gpui::{AppContext as _, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use crate::model::selection::SettingsSection;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};
use crate::ui::settings::SettingsView;

/// A daemon whose defaults list the Ensemblr Connector set to `default`,
/// with Ensemblr in `state`: the daemon lists it whatever Ensemblr does.
fn daemon(state: &Value, default: &str) -> FakeDaemon {
    let report = json!({
        "connectors": [{
            "name": "ensemblr",
            "kind": "app_on_this_computer",
            "status": "failed",
            "error": "Ensemblr isn't running",
            "default": default,
            "inherited": "allowed",
            "effective": default,
            "seen": 0,
        }],
        "named": [{"name": "ensemblr", "setting": default}],
        "ensemblr": {"state": state},
    });
    FakeDaemon::start(move |request: &Value| match request["type"].as_str() {
        Some("connectors") => json!({"ok": {"type": "connectors", "report": report}}),
        _ => refused("unsupported", "not in this test"),
    })
}

/// Lays the window out again, as a frame would.
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Settings open on Connectors in a window of its own, connected to
/// `fake`, with the Connectors read.
fn connectors_section<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (&'a mut VisualTestContext, tokio::runtime::Runtime) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        app.receive(
            ListFeed::Connected {
                client,
                tasks: Vec::new(),
            },
            cx,
        );
        app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
        app.open_settings(cx);
        app.show_settings_section(SettingsSection::Connectors, cx);
    });
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let settings = cx.new(|cx| SettingsView::new(app.clone(), cx));
        view = Some(settings.clone());
        gpui::base::Root::new(settings, window, cx)
    });
    let view = view.unwrap();
    draw(cx);
    let model = view.read_with(cx, |view, _| view.connectors_model().unwrap().clone());
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.shown().is_some())
    });
    draw(cx);
    (cx, runtime)
}

/// Checks the three Ensemblr-specific bounds for one daemon state.
fn assert_ensemblr_row(
    cx: &mut TestAppContext,
    state: &Value,
    default: &str,
    off: bool,
    warning: bool,
) {
    let fake = daemon(state, default);
    let (cx, _runtime) = connectors_section(&fake, cx);
    assert_eq!(cx.debug_bounds("ensemblr-off").is_some(), off);
    assert_eq!(cx.debug_bounds("ensemblr-warning").is_some(), warning);
    assert!(cx.debug_bounds("ensemblr-bridge").is_some());
}

#[gpui::test]
fn the_ensemblr_row_is_listed_when_ensemblr_isnt_running(cx: &mut TestAppContext) {
    // Its row, Off until the user turns it on, and where agents' messages
    // go, though nothing can send one now.
    assert_ensemblr_row(cx, &json!({"kind": "not_running"}), "off", true, false);
}

#[gpui::test]
fn the_ensemblr_row_warns_once_it_isnt_off(cx: &mut TestAppContext) {
    assert_ensemblr_row(cx, &json!({"kind": "running"}), "ask", false, true);
}
