use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use concierge_client::{ConnectorScope, TaskListEvent};
use concierge_core::{AutomationId, ConnectorSetting, ProjectId, TaskId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::{ConnectorsModel, Target};
use crate::model::grants::HELD_BACK;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::state::loading::Loading as _;

/// A connected Connector as the daemon reports it, called `name`, of `kind`,
/// with one read-only tool and its default, inherited and effective settings
/// all `default`.
fn connector(name: &str, kind: &str, default: &str) -> Value {
    json!({
        "name": name,
        "kind": kind,
        "status": "connected",
        "tools": [{"name": "list_threads", "read_only": true, "destructive": false}],
        "default": default,
        "inherited": default,
        "effective": default,
        "seen": 1,
    })
}

/// What the fake's defaults say before the test changes anything.
fn report() -> Value {
    json!({
        "connectors": [
            connector("claude.ai Slack", "online_service", "allowed"),
            connector("plugin:hm:mailspring", "app_on_this_computer", "allowed"),
        ],
        "named": [],
    })
}

/// Makes `request`'s changes to the defaults in `stored`.
fn take(stored: &Mutex<Value>, request: &Value) {
    let mut stored = stored.lock().unwrap_or_else(PoisonError::into_inner);
    for change in request["changes"].as_array().into_iter().flatten() {
        for info in stored["connectors"].as_array_mut().into_iter().flatten() {
            if info["name"] == change["connector"] {
                info["default"] = change["setting"].clone();
                info["effective"] = change["setting"].clone();
            }
        }
    }
}

fn answer(stored: &Mutex<Value>) -> Value {
    let stored = stored.lock().unwrap_or_else(PoisonError::into_inner);
    json!({"ok": {"type": "connectors", "report": *stored}})
}

/// A daemon that answers with `report` and takes every change, unless
/// `refusal` says otherwise. A change to the defaults shows in the next
/// report.
fn daemon(refusal: Option<(&'static str, &'static str)>) -> FakeDaemon {
    let stored = Arc::new(Mutex::new(report()));
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("connectors") => answer(&stored),
        Some("set_connectors") => {
            if let Some((kind, message)) = refusal {
                return refused(kind, message);
            }
            take(&stored, request);
            done()
        }
        _ => refused("unsupported", "not in this test"),
    })
}

/// A daemon like [`daemon`] that answers requests side by side, as the
/// real one does, and holds its answer to the first change until the test
/// sends on the returned channel.
fn holding_daemon() -> (FakeDaemon, Sender<()>) {
    let stored = Arc::new(Mutex::new(report()));
    let (release, held): (Sender<()>, Receiver<()>) = channel();
    let held = Mutex::new(held);
    let changes = AtomicUsize::new(0);
    let fake = FakeDaemon::start_concurrent(move |request| match request["type"].as_str() {
        Some("connectors") => answer(&stored),
        Some("set_connectors") => {
            if changes.fetch_add(1, Ordering::SeqCst) == 0 {
                let _released = held
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .recv_timeout(Duration::from_secs(10));
            }
            take(&stored, request);
            done()
        }
        _ => refused("unsupported", "not in this test"),
    });
    (fake, release)
}

/// The app connected to `fake`, and a model for `target` that has read the
/// Connectors.
fn loaded(
    fake: &FakeDaemon,
    target: Target,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<ConnectorsModel>, Runtime) {
    let (app, runtime) = connected(fake, cx);
    let model = cx.new(|cx| ConnectorsModel::new(app.clone(), target, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.shown().is_some())
    });
    (app, model, runtime)
}

/// The app connected to `fake`, before a particular model reads it.
fn connected(fake: &FakeDaemon, cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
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
    (app, runtime)
}

fn effective(model: &Entity<ConnectorsModel>, name: &str, cx: &TestAppContext) -> ConnectorSetting {
    model.read_with(cx, |model, _| {
        model
            .shown()
            .unwrap()
            .connectors
            .into_iter()
            .find(|info| info.name == name)
            .unwrap()
            .effective
    })
}

#[gpui::test]
fn a_default_changed_in_settings_shows_at_once_and_goes_out_alone(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);

    model.update(cx, |model, cx| {
        model.set(
            Some("plugin:hm:mailspring".to_owned()),
            Some(ConnectorSetting::AskFirst),
            cx,
        );
        assert!(model.is_saving());
    });
    assert_eq!(
        effective(&model, "plugin:hm:mailspring", cx),
        ConnectorSetting::AskFirst
    );
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));

    let sent = fake.requests("set_connectors");
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0],
        json!({
            "type": "set_connectors",
            "scope": {"kind": "defaults"},
            "replace": false,
            "changes": [{"connector": "plugin:hm:mailspring", "setting": "ask"}],
        })
    );
    // The daemon's next report says so too.
    assert_eq!(
        effective(&model, "plugin:hm:mailspring", cx),
        ConnectorSetting::AskFirst
    );
    assert_eq!(fake.requests("connectors").len(), 2);
}

#[gpui::test]
fn a_refused_change_goes_back_and_says_why(cx: &mut TestAppContext) {
    let fake = daemon(Some(("invalid_request", "no such Connector")));
    let (_app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);

    model.update(cx, |model, cx| {
        model.set(
            Some("claude.ai Slack".to_owned()),
            Some(ConnectorSetting::Off),
            cx,
        );
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.refusal().is_some())
    });

    model.read_with(cx, |model, _| {
        assert!(
            model
                .refusal()
                .unwrap()
                .starts_with("Couldn't change Slack.")
        );
        assert!(!model.is_saving());
    });
    assert_eq!(
        effective(&model, "claude.ai Slack", cx),
        ConnectorSetting::Allowed
    );
}

#[gpui::test]
fn a_daemon_that_doesnt_know_connectors_is_said_calmly(cx: &mut TestAppContext) {
    let fake = FakeDaemon::start(|_| refused("unsupported", "Connectors aren't supported yet"));
    let (app, _runtime) = connected(&fake, cx);
    let model =
        cx.new(|cx| ConnectorsModel::new(app.clone(), Target::Scope(ConnectorScope::Defaults), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.load_failed().is_some())
    });

    model.read_with(cx, |model, _| {
        assert!(model.is_unsupported());
        assert!(model.shown().is_none());
    });
}

#[gpui::test]
fn the_daemon_saying_the_connectors_changed_reads_them_again(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (app, _model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);
    assert_eq!(fake.requests("connectors").len(), 1);

    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::ConnectorsChanged), cx);
    });
    wait_until(cx, |_| fake.requests("connectors").len() == 2);
}

/// Sets `name` to `setting` in `model`.
fn set(
    model: &Entity<ConnectorsModel>,
    name: Option<&str>,
    setting: ConnectorSetting,
    cx: &mut TestAppContext,
) {
    model.update(cx, |model, cx| {
        model.set(name.map(str::to_owned), Some(setting), cx);
    });
}

const SLACK: &str = "claude.ai Slack";
const MAILSPRING: &str = "plugin:hm:mailspring";

#[gpui::test]
fn quick_changes_go_out_one_request_at_a_time_in_the_order_they_were_made(cx: &mut TestAppContext) {
    let (fake, release) = holding_daemon();
    let (_app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);

    set(&model, Some(SLACK), ConnectorSetting::Off, cx);
    wait_until(cx, |_| fake.requests("set_connectors").len() == 1);
    // Made while the first is still out: they wait for its answer, and
    // then go together.
    set(&model, Some(SLACK), ConnectorSetting::AskFirst, cx);
    set(&model, Some(MAILSPRING), ConnectorSetting::Off, cx);
    cx.run_until_parked();
    assert_eq!(fake.requests("set_connectors").len(), 1);
    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::AskFirst);
    assert_eq!(effective(&model, MAILSPRING, cx), ConnectorSetting::Off);

    release.send(()).unwrap();
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));

    let sent = fake.requests("set_connectors");
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0]["changes"],
        json!([{"connector": SLACK, "setting": "off"}])
    );
    assert_eq!(
        sent[1]["changes"],
        json!([
            {"connector": SLACK, "setting": "ask"},
            {"connector": MAILSPRING, "setting": "off"},
        ])
    );
    // The daemon made them in that order, so the last one stands.
    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::AskFirst);
    assert_eq!(effective(&model, MAILSPRING, cx), ConnectorSetting::Off);
}

#[gpui::test]
fn a_report_read_while_a_change_is_out_keeps_showing_the_change(cx: &mut TestAppContext) {
    let (fake, release) = holding_daemon();
    let (app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);

    set(&model, Some(SLACK), ConnectorSetting::Off, cx);
    wait_until(cx, |_| fake.requests("set_connectors").len() == 1);
    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::ConnectorsChanged), cx);
    });
    wait_until(cx, |cx| {
        fake.requests("connectors").len() == 2
            && model.read_with(cx, |model, _| !model.is_loading())
    });

    // That report doesn't have it yet; what shows still does.
    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::Off);
    model.read_with(cx, |model, _| assert!(model.is_saving()));

    release.send(()).unwrap();
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));
    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::Off);
}

#[gpui::test]
fn coming_back_with_a_change_out_reads_again_and_keeps_the_change(cx: &mut TestAppContext) {
    let (fake, release) = holding_daemon();
    let (app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);

    set(&model, Some(SLACK), ConnectorSetting::Off, cx);
    wait_until(cx, |_| fake.requests("set_connectors").len() == 1);
    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::Disconnected), cx);
    });
    // Away from the daemon, the list takes no changes.
    model.read_with(cx, |model, cx| assert!(model.is_locked(cx)));
    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
    });
    wait_until(cx, |cx| {
        fake.requests("connectors").len() == 2
            && model.read_with(cx, |model, _| !model.is_loading())
    });
    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::Off);

    release.send(()).unwrap();
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));
    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::Off);
    assert_eq!(fake.requests("set_connectors").len(), 1);
    model.read_with(cx, |model, _| assert_eq!(model.refusal(), None));
}

#[gpui::test]
fn a_new_automation_is_saved_with_its_choices_and_sends_only_later_ones(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, Target::Unsaved { project: None }, cx);
    let automation: AutomationId = "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap();

    set(&model, None, ConnectorSetting::Off, cx);
    set(&model, Some(MAILSPRING), ConnectorSetting::Allowed, cx);
    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::Off);
    // The catalog came from the defaults, and nothing went out.
    assert_eq!(
        fake.requests("connectors")[0]["scope"],
        json!({"kind": "defaults"})
    );
    let (choices, through) = model.read_with(cx, |model, _| model.choices().unwrap());
    assert_eq!(
        serde_json::to_value(&choices).unwrap(),
        json!([
            {"connector": MAILSPRING, "setting": "allowed"},
            {"connector": null, "setting": "off"},
        ])
    );
    // One made while the Automation is being saved.
    set(&model, Some(SLACK), ConnectorSetting::AskFirst, cx);
    assert_eq!(fake.requests("set_connectors").len(), 0);

    model.update(cx, |model, cx| model.saved(automation, through, cx));
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_saving()));

    let sent = fake.requests("set_connectors");
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0],
        json!({
            "type": "set_connectors",
            "scope": {"kind": "automation", "automation": automation.to_string()},
            "replace": false,
            "changes": [{"connector": SLACK, "setting": "ask"}],
        })
    );
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.target(),
            Target::Scope(ConnectorScope::Automation { automation })
        );
    });
}

#[gpui::test]
fn a_saved_choice_shows_until_the_automations_report_arrives(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, Target::Unsaved { project: None }, cx);
    let automation: AutomationId = "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap();
    set(&model, None, ConnectorSetting::Off, cx);
    let (_, through) = model.read_with(cx, |model, _| model.choices().unwrap());

    model.update(cx, |model, cx| model.saved(automation, through, cx));

    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::Off);
}

#[gpui::test]
fn a_new_automation_in_a_project_starts_from_the_projects_connectors(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, Target::Unsaved { project: None }, cx);
    let project: ProjectId = "0190f0e2-6c1e-7b1a-9f00-000000000301".parse().unwrap();
    set(&model, Some(MAILSPRING), ConnectorSetting::Off, cx);

    model.update(cx, |model, cx| model.set_unsaved_project(Some(project), cx));
    wait_until(cx, |_| fake.requests("connectors").len() == 2);

    assert_eq!(
        fake.requests("connectors")[1]["scope"],
        json!({"kind": "project", "project": project.to_string()})
    );
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_loading()));
    // What the user chose stays.
    assert_eq!(effective(&model, MAILSPRING, cx), ConnectorSetting::Off);
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.target(),
            Target::Unsaved {
                project: Some(project)
            }
        );
    });
}

#[gpui::test]
fn while_computer_use_holds_changes_back_the_list_takes_none(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);
    let session: TaskId = "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap();
    app.update(cx, |app, cx| {
        app.set_computer_use_session(Some(session), cx);
    });

    model.read_with(cx, |model, cx| assert!(model.is_locked(cx)));
    set(&model, Some(SLACK), ConnectorSetting::Off, cx);
    cx.run_until_parked();

    assert_eq!(fake.requests("set_connectors").len(), 0);
    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::Allowed);
    model.read_with(cx, |model, _| {
        assert_eq!(model.refusal(), Some(HELD_BACK.get()));
    });
}

mod ensemblr;

#[gpui::test]
fn a_connectors_technical_details_open_on_their_own_and_close_again(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);
    model.update(cx, |model, cx| {
        model.toggle("filesystem", cx);
        assert!(!model.shows_technical("filesystem"));
        model.toggle_technical("filesystem", cx);
        assert!(model.shows_technical("filesystem"));
        assert!(!model.shows_technical("Slack"));
        model.toggle_technical("filesystem", cx);
        assert!(!model.shows_technical("filesystem"));
        assert!(model.is_expanded("filesystem"));
    });
}
