use std::sync::{Arc, Mutex, PoisonError};

use concierge_client::{ConnectorScope, TaskListEvent};
use concierge_core::{AutomationId, ConnectorSetting};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::{ConnectorsModel, Target};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::state::loading::Loading as _;

fn connector(name: &str, kind: &str, default: &str) -> Value {
    json!({
        "name": name,
        "kind": kind,
        "status": "connected",
        "tools": [{"name": "list_threads", "read_only": true}],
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

/// A daemon that answers with `report` and takes every change, unless
/// `refusal` says otherwise. A change to the defaults shows in the next
/// report.
fn daemon(refusal: Option<(&'static str, &'static str)>) -> FakeDaemon {
    let stored = Arc::new(Mutex::new(report()));
    FakeDaemon::start(move |request| {
        let mut stored = stored.lock().unwrap_or_else(PoisonError::into_inner);
        match request["type"].as_str() {
            Some("connectors") => json!({"ok": {"type": "connectors", "report": *stored}}),
            Some("set_connectors") => {
                if let Some((kind, message)) = refusal {
                    return refused(kind, message);
                }
                for change in request["changes"].as_array().into_iter().flatten() {
                    for info in stored["connectors"].as_array_mut().into_iter().flatten() {
                        if info["name"] == change["connector"] {
                            info["default"] = change["setting"].clone();
                            info["effective"] = change["setting"].clone();
                        }
                    }
                }
                done()
            }
            _ => refused("unsupported", "not in this test"),
        }
    })
}

/// The app connected to `fake`, and a model for `target` that has read the
/// Connectors.
fn loaded(
    fake: &FakeDaemon,
    target: Target,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<ConnectorsModel>, Runtime) {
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
    let model = cx.new(|cx| ConnectorsModel::new(app.clone(), target, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.shown().is_some())
    });
    (app, model, runtime)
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
                .starts_with("Couldn't change Slack:")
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

#[gpui::test]
fn a_new_automation_keeps_its_choices_until_saved_then_sends_them_all(cx: &mut TestAppContext) {
    let fake = daemon(None);
    let (_app, model, _runtime) = loaded(&fake, Target::Unsaved, cx);
    let automation: AutomationId = "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap();

    model.update(cx, |model, cx| {
        model.set(None, Some(ConnectorSetting::Off), cx);
        model.set(
            Some("plugin:hm:mailspring".to_owned()),
            Some(ConnectorSetting::Allowed),
            cx,
        );
    });
    assert_eq!(
        effective(&model, "claude.ai Slack", cx),
        ConnectorSetting::Off
    );
    assert_eq!(fake.requests("set_connectors").len(), 0);
    // The catalog came from the defaults.
    assert_eq!(
        fake.requests("connectors")[0]["scope"],
        json!({"kind": "defaults"})
    );

    model.update(cx, |model, cx| model.adopt(automation, cx));
    wait_until(cx, |_| fake.requests("set_connectors").len() == 1);

    assert_eq!(
        fake.requests("set_connectors")[0],
        json!({
            "type": "set_connectors",
            "scope": {"kind": "automation", "automation": automation.to_string()},
            "replace": true,
            "changes": [
                {"connector": "plugin:hm:mailspring", "setting": "allowed"},
                {"connector": null, "setting": "off"},
            ],
        })
    );
    model.read_with(cx, |model, _| {
        assert_eq!(
            model.target(),
            Target::Scope(ConnectorScope::Automation { automation })
        );
    });
}
