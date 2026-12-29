use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use concierge_client::TaskListEvent;
use ensemblr_ui::test_support::draw;
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use crate::model::selection::SettingsSection;
use crate::state::app::ListFeed;
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};
use crate::ui::settings::SettingsView;
use crate::ui::settings::view::tests::open_connected;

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

/// The Bridge Task the report names in [`bridge_daemon`].
const BRIDGE_TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

/// A daemon whose Ensemblr runs and whose Bridge Task's Connector is Off
/// while `off` says so.
///
/// Returns the fake daemon.
fn bridge_daemon(off: Arc<AtomicBool>) -> FakeDaemon {
    FakeDaemon::start(move |request: &Value| match request["type"].as_str() {
        Some("connectors") => json!({"ok": {"type": "connectors", "report": {
            "connectors": [{
                "name": "ensemblr",
                "kind": "app_on_this_computer",
                "status": "connected",
                "tools": [],
                "default": "off",
                "inherited": "allowed",
                "effective": "off",
                "seen": 0,
            }],
            "named": [],
            "ensemblr": {
                "state": {"kind": "running"},
                "task": BRIDGE_TASK,
                "task_off": off.load(Ordering::SeqCst),
            },
        }}}),
        _ => refused("unsupported", "not in this test"),
    })
}

/// Settings open on `section` as [`open_connected`] leaves it, with the
/// Connectors read, for `fake` and through `cx`.
fn open_section<'a>(
    fake: &FakeDaemon,
    section: SettingsSection,
    cx: &'a mut TestAppContext,
) -> (
    Entity<SettingsView>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    let (_app, view, cx, runtime) = open_connected(fake, section, cx);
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

#[gpui::test]
fn the_picker_says_the_connector_is_off(cx: &mut TestAppContext) {
    let fake = bridge_daemon(Arc::new(AtomicBool::new(true)));

    let (_view, cx, _runtime) = open_section(&fake, SettingsSection::Ensemblr, cx);

    assert!(cx.debug_bounds("ensemblr-bridge-off").is_some());
}

#[gpui::test]
fn the_line_goes_when_it_is_turned_on_elsewhere(cx: &mut TestAppContext) {
    let off = Arc::new(AtomicBool::new(true));
    let fake = bridge_daemon(off.clone());
    let (app, view, cx, _runtime) = open_connected(&fake, SettingsSection::Ensemblr, cx);
    let model = view.read_with(cx, |view, _| view.connectors_model().clone());
    let said_off = move |cx: &mut TestAppContext| {
        model.read_with(cx, |model, _| {
            model
                .shown()
                .and_then(|report| report.ensemblr)
                .map(|bridge| bridge.task_off)
        })
    };
    wait_until(cx, |cx| said_off(cx) == Some(true));

    off.store(false, Ordering::SeqCst);
    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::ConnectorsChanged), cx);
    });
    wait_until(cx, |cx| said_off(cx) == Some(false));
    draw(cx);

    assert!(cx.debug_bounds("ensemblr-bridge-off").is_none());
    assert!(cx.debug_bounds("ensemblr-bridge").is_some());
}
