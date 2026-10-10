use std::io;
use std::path::PathBuf;

use concierge_client::{ClientError, DefaultsWithModels};
use concierge_core::{AccessLevel, ApprovalMode, Grant, ThinkingLevel};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::DefaultsModel;
use crate::model::defaults::DefaultsChange;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

/// What the fake stores before the test changes anything.
fn stored() -> Value {
    json!({
        "access": "full_access",
        "approval_mode": "ask",
        "grants": ["browser_control", "computer_use"],
        "follow_last_choice": true,
    })
}

fn answer(defaults: &Value) -> Value {
    json!({"ok": {"type": "new_task_defaults", "defaults": defaults, "models": [
        {"value": "default", "display_name": "Default (recommended)"},
        {"value": "opus", "display_name": "Opus 5.5", "thinking_levels": ["low", "max"]},
    ]}})
}

/// A daemon that stores what it is sent, unless `refusal` says otherwise.
fn daemon(refusal: Option<(&'static str, &'static str)>) -> FakeDaemon {
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("new_task_defaults") => answer(&stored()),
        Some("set_new_task_defaults") => match refusal {
            Some((kind, message)) => refused(kind, message),
            None => answer(&request["defaults"]),
        },
        _ => refused("unsupported", "not in this test"),
    })
}

/// The defaults read from `fake`, with the app connected to it.
fn loaded(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<DefaultsModel>, Runtime) {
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
    });
    let model = cx.new(|cx| DefaultsModel::new(app.clone(), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.shown().is_some())
    });
    (app, model, runtime)
}

#[gpui::test]
fn a_change_shows_what_was_asked_until_the_daemon_stores_it(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Follow(false), cx);
        assert!(!model.shown().unwrap().follow_last_choice);
        assert!(model.is_saving());
    });

    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));
    let sent = fake.requests("set_new_task_defaults");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["defaults"]["follow_last_choice"], json!(false));
    model.read_with(cx, |model, _| {
        assert!(!model.shown().unwrap().follow_last_choice);
        assert_eq!(model.refusal(), None);
    });
}

#[gpui::test]
fn the_models_come_with_the_defaults_and_a_model_or_level_saves_without_asking(
    cx: &mut TestAppContext,
) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, cx);
    let offered: Vec<String> = model.read_with(cx, |model, _| {
        model
            .models()
            .iter()
            .map(|model| model.value.clone())
            .collect()
    });

    let asked = model.update(cx, |model, cx| {
        let asked = model.ask(DefaultsChange::Model(Some("opus".to_owned())), cx);
        assert_eq!(model.shown().unwrap().model.as_deref(), Some("opus"));
        asked
    });
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));
    model.update(cx, |model, cx| {
        assert_eq!(
            model.ask(DefaultsChange::Thinking(Some(ThinkingLevel::Max)), cx),
            None
        );
    });
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));

    assert_eq!(offered, ["default", "opus"]);
    assert_eq!(asked, None);
    let sent = fake.requests("set_new_task_defaults");
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["defaults"]["model"], json!("opus"));
    assert_eq!(sent[1]["defaults"]["model"], json!("opus"));
    assert_eq!(sent[1]["defaults"]["thinking_level"], json!("max"));
    model.read_with(cx, |model, _| {
        let shown = model.shown().unwrap();
        assert_eq!(shown.model.as_deref(), Some("opus"));
        assert_eq!(shown.thinking_level, Some(ThinkingLevel::Max));
        assert_eq!(
            model.models()[1].thinking_levels,
            Some(vec![ThinkingLevel::Low, ThinkingLevel::Max])
        );
        assert_eq!(model.models()[0].thinking_levels, None);
    });
}

#[gpui::test]
fn lowering_the_level_switches_grants_off_and_says_so(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, cx);

    let asked = model.update(cx, |model, cx| {
        model.ask(DefaultsChange::Access(AccessLevel::FolderAccess), cx)
    });

    assert_eq!(asked, None);
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));
    let sent = fake.requests("set_new_task_defaults");
    assert_eq!(sent[0]["defaults"]["grants"], json!(["browser_control"]));
    model.read_with(cx, |model, _| {
        assert_eq!(model.shown().unwrap().grants, [Grant::BrowserControl]);
        assert_eq!(
            model.note(),
            Some("Computer use is now off: Folder access doesn't permit it.")
        );
    });
}

#[gpui::test]
fn a_widening_change_waits_for_the_user_to_confirm(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, cx);

    let asked = model.update(cx, |model, cx| {
        model.ask(DefaultsChange::Approval(ApprovalMode::Auto), cx)
    });

    assert_eq!(asked.unwrap().title, "Start every new Task in Auto?");
    cx.run_until_parked();
    assert_eq!(fake.requests("set_new_task_defaults").len(), 0);
    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Approval(ApprovalMode::Auto), cx);
    });
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));
    assert_eq!(fake.requests("set_new_task_defaults").len(), 1);
    model.read_with(cx, |model, _| {
        assert_eq!(model.shown().unwrap().approval_mode, ApprovalMode::Auto);
    });
}

#[gpui::test]
fn a_refusal_shows_and_the_stored_defaults_come_back(cx: &mut TestAppContext) {
    let fake = daemon(Some(("sandbox_unavailable", "bubblewrap isn't installed")));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Access(AccessLevel::HomeAccess), cx);
    });
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));

    model.read_with(cx, |model, _| {
        assert_eq!(model.shown().unwrap().access, AccessLevel::FullAccess);
        assert_eq!(
            model.refusal(),
            Some("Couldn't change the defaults: bubblewrap isn't installed")
        );
        assert_eq!(model.no_sandbox(), Some("bubblewrap isn't installed"));
        assert_eq!(model.note(), None);
    });
}

/// The daemon's answer to a save that stored `defaults`.
fn stored_answer(defaults: &concierge_client::NewTaskDefaults) -> DefaultsWithModels {
    DefaultsWithModels {
        defaults: defaults.clone(),
        models: Vec::new(),
    }
}

fn unreachable() -> ClientError {
    ClientError::Unreachable {
        socket: PathBuf::from("/run/user/1000/concierge.sock"),
        source: io::Error::other("gone"),
    }
}

#[gpui::test]
fn an_overtaken_save_that_succeeds_is_still_stored(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        let before = model.shown().cloned().unwrap();
        let first = concierge_client::NewTaskDefaults {
            follow_last_choice: false,
            ..before.clone()
        };
        let second = concierge_client::NewTaskDefaults {
            approval_mode: ApprovalMode::Auto,
            ..first.clone()
        };
        // Two saves on their way; the first answers first.
        model.saves = 2;
        model.asked = Some(second.clone());

        model.saved(1, Ok(stored_answer(&first)), cx);
        assert_eq!(model.stored.as_ref(), Some(&first));
        assert_eq!(model.shown(), Some(&second), "still waiting for the latest");

        model.saved(2, Err(unreachable()), cx);
        assert_eq!(model.shown(), Some(&first));
        assert!(model.refusal().is_some());
    });
}

#[gpui::test]
fn an_earlier_answer_arriving_late_doesnt_undo_a_later_one(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        let before = model.shown().cloned().unwrap();
        let first = concierge_client::NewTaskDefaults {
            follow_last_choice: false,
            ..before.clone()
        };
        let second = concierge_client::NewTaskDefaults {
            thinking_level: Some(ThinkingLevel::High),
            ..first.clone()
        };
        model.saves = 2;
        model.asked = Some(second.clone());

        model.saved(2, Ok(stored_answer(&second)), cx);
        model.saved(1, Ok(stored_answer(&first)), cx);

        assert_eq!(model.shown(), Some(&second));
        assert_eq!(model.refusal(), None);
    });
}
