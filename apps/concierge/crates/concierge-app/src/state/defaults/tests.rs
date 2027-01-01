use crate::state::app::tests::connected;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, ThinkingLevel};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::DefaultsModel;
use crate::model::defaults::DefaultsChange;
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};
use crate::state::value::Setting as _;

/// What the fake stores before the test changes anything.
fn stored() -> Value {
    json!({
        "access": "full_access",
        "approval_mode": "ask",
        "grants": ["browser_control", "computer_use"],
        "follow_last_choice": true,
    })
}

/// The daemon's answer to a defaults request: `defaults`, two models, and no
/// installed Harness or star.
fn answer(defaults: &Value) -> Value {
    json!({"ok": {"type": "new_task_defaults", "defaults": defaults, "models": [
        {"value": "default", "display_name": "Default (recommended)"},
        {"value": "opus", "display_name": "Opus 5.5", "thinking_levels": ["low", "max"]},
    ], "installed_harnesses": [], "starred_models": [], "harness_models": []}})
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
    let (app, runtime) = connected(fake, cx);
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
        assert!(model.value.is_saving());
    });

    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });
    let sent = fake.requests("set_new_task_defaults");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["defaults"]["follow_last_choice"], json!(false));
    model.read_with(cx, |model, _| {
        assert!(!model.shown().unwrap().follow_last_choice);
        assert_eq!(model.refusal(), None);
    });
}

#[gpui::test]
fn what_agents_may_start_is_saved_whole(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, cx);

    for change in [
        DefaultsChange::CrossHarness(false),
        DefaultsChange::NativeSubagents(Harness::Muse, false),
    ] {
        model.update(cx, |model, cx| {
            assert_eq!(model.ask(change, cx), None);
        });
        wait_until(cx, |cx| {
            model.read_with(cx, |model, _| !model.value.is_saving())
        });
    }

    let sent = fake.requests("set_new_task_defaults");
    assert_eq!(
        sent.last().unwrap()["defaults"]["agents"],
        json!({
            "cross_harness": false,
            "native": {"claude_code": true, "codex": true, "muse": false},
        })
    );
}

#[gpui::test]
fn a_change_leaves_the_default_account_to_the_account_section(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("new_task_defaults") => {
            let mut defaults = stored();
            defaults["account"] = json!("this-machine");
            answer(&defaults)
        }
        Some("set_new_task_defaults") => answer(&request["defaults"]),
        _ => refused("unsupported", "not in this test"),
    });
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Follow(false), cx);
    });

    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });
    let sent = fake.requests("set_new_task_defaults");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["defaults"].get("account"), None);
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
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });
    model.update(cx, |model, cx| {
        assert_eq!(
            model.ask(DefaultsChange::Thinking(Some(ThinkingLevel::Max)), cx),
            None
        );
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });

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
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });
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
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });
    assert_eq!(fake.requests("set_new_task_defaults").len(), 1);
    model.read_with(cx, |model, _| {
        assert_eq!(model.shown().unwrap().approval_mode, ApprovalMode::Auto);
    });
}

#[gpui::test]
fn never_ask_as_the_default_waits_for_its_own_confirmation(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, cx);

    let asked = model.update(cx, |model, cx| {
        model.ask(DefaultsChange::Approval(ApprovalMode::NeverAsk), cx)
    });

    let asked = asked.unwrap();
    assert_eq!(asked.title, "Start every new Task in Never ask?");
    assert_eq!(asked.confirm, "Use Never ask");
    assert!(
        asked
            .detail
            .contains("deletes files for good without asking")
    );
    cx.run_until_parked();
    assert_eq!(fake.requests("set_new_task_defaults").len(), 0);
    model.read_with(cx, |model, _| {
        assert_eq!(model.shown().unwrap().approval_mode, ApprovalMode::Ask);
    });

    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Approval(ApprovalMode::NeverAsk), cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });
    assert_eq!(
        fake.requests("set_new_task_defaults")[0]["defaults"]["approval_mode"],
        "never_ask"
    );
}

#[gpui::test]
fn a_refusal_shows_and_the_stored_defaults_come_back(cx: &mut TestAppContext) {
    let fake = daemon(Some(("sandbox_unavailable", "bubblewrap isn't installed")));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Access(AccessLevel::HomeAccess), cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });

    model.read_with(cx, |model, _| {
        assert_eq!(model.shown().unwrap().access, AccessLevel::FullAccess);
        assert_eq!(
            model.refusal(),
            Some("Couldn't change the defaults. Try again. (bubblewrap isn't installed)")
        );
        assert_eq!(model.no_sandbox(), Some("bubblewrap isn't installed"));
        assert_eq!(model.note(), None);
    });
}

/// A daemon that holds its first `set_new_task_defaults` until `gate` opens
/// and counts the ones it has been sent in `received`.
fn held_daemon(gate: &Arc<AtomicBool>, received: &Arc<AtomicUsize>) -> FakeDaemon {
    let (gate, received) = (Arc::clone(gate), Arc::clone(received));
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("new_task_defaults") => answer(&stored()),
        Some("set_new_task_defaults") => {
            if received.fetch_add(1, Ordering::SeqCst) == 0 {
                while !gate.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(2));
                }
            }
            answer(&request["defaults"])
        }
        _ => refused("unsupported", "not in this test"),
    })
}

#[gpui::test]
fn changes_made_while_a_save_is_on_its_way_collapse_into_one_sent_last(cx: &mut TestAppContext) {
    let (gate, received) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicUsize::new(0)),
    );
    let fake = held_daemon(&gate, &received);
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Follow(false), cx);
        model.change(DefaultsChange::Thinking(Some(ThinkingLevel::Low)), cx);
        model.change(DefaultsChange::Thinking(Some(ThinkingLevel::High)), cx);
        model.change(DefaultsChange::Thinking(Some(ThinkingLevel::Max)), cx);
        let shown = model.shown().unwrap();
        assert_eq!(shown.thinking_level, Some(ThinkingLevel::Max));
        assert!(!shown.follow_last_choice);
    });
    wait_until(cx, |_| received.load(Ordering::SeqCst) == 1);
    // The first save is held; nothing else may be sent behind it.
    thread::sleep(Duration::from_millis(100));
    cx.run_until_parked();
    assert_eq!(received.load(Ordering::SeqCst), 1, "one save in flight");
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.shown().unwrap().thinking_level,
            Some(ThinkingLevel::Max)
        );
    });

    gate.store(true, Ordering::SeqCst);
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });

    let sent = fake.requests("set_new_task_defaults");
    assert_eq!(sent.len(), 2, "the three later changes are one save");
    assert_eq!(sent[0]["defaults"]["follow_last_choice"], json!(false));
    assert_eq!(sent[0]["defaults"]["thinking_level"], Value::Null);
    assert_eq!(sent[1]["defaults"]["thinking_level"], json!("max"));
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.shown().unwrap().thinking_level,
            Some(ThinkingLevel::Max)
        );
        assert_eq!(model.refusal(), None);
    });
}

#[gpui::test]
fn the_save_after_a_refusal_still_goes_out_and_only_the_last_answer_shows(cx: &mut TestAppContext) {
    let received = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&received);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("new_task_defaults") => answer(&stored()),
        Some("set_new_task_defaults") => {
            if count.fetch_add(1, Ordering::SeqCst) == 0 {
                refused("invalid_request", "first one refused")
            } else {
                answer(&request["defaults"])
            }
        }
        _ => refused("unsupported", "not in this test"),
    });
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Follow(false), cx);
        model.change(DefaultsChange::Thinking(Some(ThinkingLevel::High)), cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });

    assert_eq!(received.load(Ordering::SeqCst), 2);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.refusal(),
            None,
            "the refusal was about older defaults"
        );
        assert_eq!(
            model.shown().unwrap().thinking_level,
            Some(ThinkingLevel::High)
        );
    });
}

#[gpui::test]
fn a_refusal_of_the_last_save_shows_and_the_stored_defaults_come_back(cx: &mut TestAppContext) {
    let fake = daemon(Some(("invalid_request", "nope")));
    let (_app, model, _runtime) = loaded(&fake, cx);

    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Follow(false), cx);
        model.change(DefaultsChange::Thinking(Some(ThinkingLevel::High)), cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });

    assert_eq!(fake.requests("set_new_task_defaults").len(), 2);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.refusal(),
            Some("Couldn't change the defaults. Try again. (nope)")
        );
        assert!(model.shown().unwrap().follow_last_choice);
    });
}

#[gpui::test]
fn a_saved_default_harness_reaches_the_new_task_picker(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("new_task_defaults") => json!({"ok": {
            "type": "new_task_defaults",
            "defaults": stored(),
            "models": [],
            "installed_harnesses": ["claude-code", "codex"],
            "starred_models": [],
            "harness_models": [],
        }}),
        Some("set_new_task_defaults") => json!({"ok": {
            "type": "new_task_defaults",
            "defaults": request["defaults"],
            "models": [],
            "installed_harnesses": ["claude-code", "codex", "pi", "muse"],
            "starred_models": [],
            "harness_models": [],
        }}),
        _ => refused("unsupported", "not in this test"),
    });
    let (app, model, _runtime) = loaded(&fake, cx);

    let asked = model.update(cx, |model, cx| {
        model.ask(DefaultsChange::Harness(Harness::Codex), cx)
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });

    assert_eq!(asked, None);
    model.read_with(cx, |model, _| {
        assert_eq!(model.installed_harnesses(), Harness::ALL);
        assert_eq!(model.shown().unwrap().harness, Some(Harness::Codex));
    });
    let sent = fake.requests("set_new_task_defaults");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["defaults"]["harness"], json!("codex"));
    app.read_with(cx, |app, _| {
        assert_eq!(app.new_task_harness().chosen(), Some(Harness::Codex));
    });
}

#[gpui::test]
fn a_read_overtaken_by_a_save_keeps_the_saved_defaults(cx: &mut TestAppContext) {
    let (release, held) = std::sync::mpsc::channel();
    let held = std::sync::Mutex::new(held);
    let gate = Arc::new(AtomicBool::new(false));
    let reading = Arc::clone(&gate);
    let fake = FakeDaemon::start_concurrent(move |request| match request["type"].as_str() {
        Some("new_task_defaults") => {
            if reading.load(Ordering::SeqCst) {
                held.lock().unwrap().recv().unwrap();
            }
            answer(&stored())
        }
        Some("set_new_task_defaults") => answer(&request["defaults"]),
        _ => refused("unsupported", "not in this test"),
    });
    let (_app, model, _runtime) = loaded(&fake, cx);
    let count = fake.requests("new_task_defaults").len();
    gate.store(true, Ordering::SeqCst);
    model.update(cx, DefaultsModel::reload);
    wait_until(cx, |_| fake.requests("new_task_defaults").len() > count);
    model.update(cx, |model, cx| {
        model.change(DefaultsChange::Follow(false), cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| !model.value.is_saving())
    });
    release.send(()).unwrap();
    cx.run_until_parked();
    model.read_with(cx, |model, _| {
        assert!(!model.shown().unwrap().follow_last_choice);
    });
}
