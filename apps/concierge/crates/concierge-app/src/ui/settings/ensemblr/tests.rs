use concierge_client::TaskListEvent;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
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
            "tools": [],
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

/// Settings open on `section` in a window of its own, connected to `fake`,
/// with the Connectors read.
fn open_section<'a>(
    fake: &FakeDaemon,
    section: SettingsSection,
    cx: &'a mut TestAppContext,
) -> (
    Entity<SettingsView>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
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
        app.show_settings_section(section, cx);
    });
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let settings = cx.new(|cx| SettingsView::new(app.clone(), cx));
        view = Some(settings.clone());
        gpui::base::Root::new(settings, window, cx)
    });
    let view = view.unwrap();
    draw(cx);
    let model = view.read_with(cx, |view, _| view.connectors_model().clone());
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.shown().is_some())
    });
    draw(cx);
    (view, cx, runtime)
}

/// Checks the Ensemblr Bridge pane for one daemon state.
fn assert_pane(cx: &mut TestAppContext, state: &Value, default: &str, off: bool, warning: bool) {
    let fake = daemon(state, default);
    let (_view, cx, _runtime) = open_section(&fake, SettingsSection::Ensemblr, cx);
    assert!(cx.debug_bounds("ensemblr-state").is_some());
    assert_eq!(cx.debug_bounds("ensemblr-off").is_some(), off);
    assert_eq!(cx.debug_bounds("ensemblr-warning").is_some(), warning);
    assert!(cx.debug_bounds("ensemblr-bridge").is_some());
}

#[gpui::test]
fn the_pane_is_off_until_the_user_turns_it_on_and_says_where_messages_go(cx: &mut TestAppContext) {
    // Off, and where agents' messages go, though nothing can send one now.
    assert_pane(cx, &json!({"kind": "not_running"}), "off", true, false);
}

#[gpui::test]
fn the_pane_warns_once_the_default_isnt_off(cx: &mut TestAppContext) {
    assert_pane(cx, &json!({"kind": "running"}), "ask", false, true);
}

#[gpui::test]
fn the_connectors_pane_doesnt_list_the_ensemblr_connector(cx: &mut TestAppContext) {
    let fake = daemon(&json!({"kind": "running"}), "ask");
    let (_view, cx, _runtime) = open_section(&fake, SettingsSection::Connectors, cx);
    assert!(cx.debug_bounds("ensemblr-warning").is_none());
    assert!(cx.debug_bounds("ensemblr-bridge").is_none());
}

#[gpui::test]
fn the_section_is_in_the_list_only_where_ensemblr_was_run(cx: &mut TestAppContext) {
    let fake = daemon(&json!({"kind": "not_running"}), "off");
    let (view, cx, _runtime) = open_section(&fake, SettingsSection::Connectors, cx);
    assert!(view.read_with(cx, SettingsView::shows_ensemblr));
}

#[gpui::test]
fn the_section_is_left_out_while_ensemblr_isnt_installed(cx: &mut TestAppContext) {
    let fake = daemon(&json!({"kind": "not_installed"}), "off");
    let (view, cx, _runtime) = open_section(&fake, SettingsSection::Connectors, cx);
    assert!(!view.read_with(cx, SettingsView::shows_ensemblr));
}

#[gpui::test]
fn a_hidden_section_that_was_shown_shows_connectors_instead(cx: &mut TestAppContext) {
    let fake = daemon(&json!({"kind": "not_installed"}), "off");
    let (view, cx, _runtime) = open_section(&fake, SettingsSection::Ensemblr, cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.built_panes()),
        (true, false)
    );
}
