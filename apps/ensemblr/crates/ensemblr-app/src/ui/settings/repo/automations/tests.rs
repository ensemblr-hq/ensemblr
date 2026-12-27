//! The section draws what the entity holds, and says why Run now is off.

use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::paths::Places;
use gpui::{AppContext as _, TestAppContext};
use serde_json::{Value, json};

use super::AutomationsSection;
use crate::model::automations::RunNow;
use crate::model::automations::testing::{list, view};
use crate::model::workspaces::testing::{project, project_id, workspace};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::automations::Automations;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
use crate::strings::automations as words;

/// Serialises `value`.
///
/// # Arguments
///
/// * `value` - What to turn into JSON.
///
/// # Returns
///
/// Its JSON form.
///
/// # Panics
///
/// When `value` can't be serialised.
fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

#[test]
fn every_reason_run_now_is_off_has_words_of_its_own() {
    let reasons = [RunNow::Off, RunNow::Changed, RunNow::Busy];

    let tips: Vec<&str> = reasons.into_iter().map(words::run_now_tip).collect();

    assert!(tips.iter().all(|tip| !tip.is_empty()));
    assert!(!tips.contains(&words::run_now_tip(RunNow::Ready)));
    for (at, tip) in tips.iter().enumerate() {
        assert!(!tips[at + 1..].contains(tip), "{tip} says two things");
    }
}

#[gpui::test]
fn the_section_draws_the_rows_of_the_list_the_daemon_gave(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let shown = list(
        vec![
            view("nightly", "just nightly", AutomationState::On),
            view("weekly", "just weekly", AutomationState::Changed),
        ],
        true,
    );
    let answer = {
        let mut answer = to_json(&shown);
        answer["type"] = json!("automation");
        answer["answer"] = json!("listed");
        json!({"ok": answer})
    };
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(
            &json!([to_json(project(1, "concierge"))]),
            &json!([to_json(workspace(1, 1, "scripts"))]),
        ),
        Some("automation") => answer.clone(),
        _ => done(),
    });
    let dir = std::env::temp_dir().join("ensemblr-app-test-automations-section");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });

    let (section, cx) = cx.add_window_view(|_, cx| {
        let state = cx.new(|cx| Automations::new(app, Some(project_id(1)), cx));
        AutomationsSection::new(state, cx)
    });
    wait_until(cx, |cx| {
        section.read_with(cx, |section, cx| section.state.read(cx).list().is_some())
    });
    cx.run_until_parked();

    section.read_with(cx, |section, cx| {
        let held = section.state.read(cx).list().expect("the list came");
        assert_eq!(held, &shown);
    });
}

#[gpui::test]
fn a_commands_switch_sends_the_command_its_row_shows(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let shown = list(
        vec![view("nightly", "just nightly", AutomationState::Off)],
        false,
    );
    let answer = {
        let mut answer = to_json(&shown);
        answer["type"] = json!("automation");
        answer["answer"] = json!("listed");
        json!({"ok": answer})
    };
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(
            &json!([to_json(project(1, "concierge"))]),
            &json!([to_json(workspace(1, 1, "scripts"))]),
        ),
        Some("automation") => answer.clone(),
        _ => done(),
    });
    let dir = std::env::temp_dir().join("ensemblr-app-test-automations-switch");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let (section, cx) = cx.add_window_view(|_, cx| {
        let state = cx.new(|cx| Automations::new(app, Some(project_id(1)), cx));
        AutomationsSection::new(state, cx)
    });
    wait_until(cx, |cx| {
        section.read_with(cx, |section, cx| {
            let state = section.state.read(cx);
            state.list().is_some() && !state.pending()
        })
    });
    ensemblr_ui::probe::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let at = ensemblr_ui::probe::bounds("automation-switch-0")
        .expect("the switch draws")
        .center();

    cx.simulate_click(at, gpui::Modifiers::none());

    let enable = || {
        let sent = fake.requests("automation");
        sent.into_iter().find(|request| request["op"] == "enable")
    };
    wait_until(cx, |_| enable().is_some());
    assert_eq!(
        enable().expect("sent")["shown"],
        to_json(shown.automations[0].action.shown(shown.links_shown))
    );
}
