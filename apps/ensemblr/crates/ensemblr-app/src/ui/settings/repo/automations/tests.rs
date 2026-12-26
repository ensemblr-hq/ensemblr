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
