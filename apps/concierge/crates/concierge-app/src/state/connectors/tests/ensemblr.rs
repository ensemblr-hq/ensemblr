//! The Ensemblr Connector in the model (ADR 0124): the Bridge Task the
//! defaults pick, and a scope's Other Connectors, which never reaches it.

use std::sync::{Arc, Mutex, PoisonError};

use concierge_client::ConnectorScope;
use concierge_core::{ConnectorSetting, TaskId};
use gpui::{Entity, TestAppContext};
use serde_json::{Value, json};

use super::{effective, loaded, set};
use crate::model::connectors::ensemblr::BRIDGE_REFUSED;
use crate::state::connectors::{ConnectorsModel, Target};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000007";
/// A Task the fake refuses as archived.
const ARCHIVED: &str = "0190f0e2-6c1e-7b1a-9f00-000000000008";
const SLACK: &str = "claude.ai Slack";

fn task() -> TaskId {
    TASK.parse().unwrap()
}

/// The defaults with Ensemblr running and no Bridge Task, or a Task's
/// report in which its Project allows the Ensemblr Connector.
fn report() -> Value {
    let connector = |name: &str, kind: &str, status: &str| {
        json!({
            "name": name,
            "kind": kind,
            "status": status,
            "tools": [],
            "default": "off",
            "inherited": "allowed",
            "effective": "allowed",
            "seen": 1,
        })
    };
    json!({
        "connectors": [
            connector("ensemblr", "app_on_this_computer", "connected"),
            connector(SLACK, "online_service", "connected"),
        ],
        "named": [],
        "ensemblr": {"state": {"kind": "running"}},
    })
}

/// A daemon that keeps the Bridge Task it is given, unless it refuses the
/// archived one.
fn daemon() -> FakeDaemon {
    let stored = Arc::new(Mutex::new(report()));
    FakeDaemon::start(move |request| {
        let mut stored = stored.lock().unwrap_or_else(PoisonError::into_inner);
        match request["type"].as_str() {
            Some("connectors") => json!({"ok": {"type": "connectors", "report": *stored}}),
            Some("set_ensemblr_task") if request["task"] == json!(ARCHIVED) => {
                refused("archived", "that Task is archived")
            }
            Some("set_ensemblr_task") => {
                stored["ensemblr"]["task"] = request.get("task").cloned().unwrap_or(Value::Null);
                done()
            }
            Some("set_connectors") => done(),
            _ => refused("unsupported", "not in this test"),
        }
    })
}

fn bridge_task(model: &Entity<ConnectorsModel>, cx: &TestAppContext) -> Option<TaskId> {
    model.read_with(cx, |model, _| model.shown().unwrap().ensemblr.unwrap().task)
}

#[gpui::test]
fn picking_a_bridge_task_sets_it(cx: &mut TestAppContext) {
    let fake = daemon();
    let (_app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);
    assert_eq!(bridge_task(&model, cx), None);

    model.update(cx, |model, cx| model.set_bridge_task(Some(task()), cx));
    // It shows at once.
    assert_eq!(bridge_task(&model, cx), Some(task()));
    wait_until(cx, |cx| {
        fake.requests("connectors").len() == 2
            && model.read_with(cx, |model, _| !model.is_loading())
    });

    assert_eq!(
        fake.requests("set_ensemblr_task"),
        vec![json!({"type": "set_ensemblr_task", "task": TASK})]
    );
    // And the daemon's next report says so too.
    assert_eq!(bridge_task(&model, cx), Some(task()));

    model.update(cx, |model, cx| model.set_bridge_task(None, cx));
    assert_eq!(bridge_task(&model, cx), None);
    wait_until(cx, |_| fake.requests("connectors").len() == 3);
    let cleared = fake.requests("set_ensemblr_task");
    assert!(cleared[1].get("task").is_none_or(Value::is_null));
    assert_eq!(bridge_task(&model, cx), None);
    model.read_with(cx, |model, _| assert_eq!(model.refusal(), None));
}

#[gpui::test]
fn a_refused_bridge_task_goes_back_and_says_why(cx: &mut TestAppContext) {
    let fake = daemon();
    let (_app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);
    let archived: TaskId = ARCHIVED.parse().unwrap();

    model.update(cx, |model, cx| model.set_bridge_task(Some(archived), cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.refusal().is_some())
    });

    assert_eq!(bridge_task(&model, cx), None);
    model.read_with(cx, |model, _| {
        assert!(model.refusal().unwrap().starts_with(BRIDGE_REFUSED.get()));
    });
}

#[gpui::test]
fn a_refused_pick_doesnt_leave_an_error_on_the_newer_successful_pick(cx: &mut TestAppContext) {
    let fake = daemon();
    let (_app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);
    let archived: TaskId = ARCHIVED.parse().unwrap();

    model.update(cx, |model, cx| {
        model.set_bridge_task(Some(archived), cx);
        model.set_bridge_task(Some(task()), cx);
    });
    // The latest pick shows while the first request is still out.
    assert_eq!(bridge_task(&model, cx), Some(task()));
    wait_until(cx, |cx| {
        fake.requests("set_ensemblr_task").len() == 2
            && fake.requests("connectors").len() == 2
            && model.read_with(cx, |model, _| !model.is_loading())
    });

    assert_eq!(
        fake.requests("set_ensemblr_task"),
        vec![
            json!({"type": "set_ensemblr_task", "task": ARCHIVED}),
            json!({"type": "set_ensemblr_task", "task": TASK}),
        ]
    );
    assert_eq!(bridge_task(&model, cx), Some(task()));
    model.read_with(cx, |model, _| assert_eq!(model.refusal(), None));
}

#[gpui::test]
fn a_scopes_others_never_moves_the_ensemblr_row(cx: &mut TestAppContext) {
    let fake = daemon();
    let task_scope = ConnectorScope::Task { task: task() };
    let (_app, model, _runtime) = loaded(&fake, Target::Scope(task_scope), cx);

    // Other Connectors: Off, as a Task limited to the ones it names.
    set(&model, None, ConnectorSetting::Off, cx);

    assert_eq!(effective(&model, SLACK, cx), ConnectorSetting::Off);
    assert_eq!(effective(&model, "ensemblr", cx), ConnectorSetting::Allowed);
    // Named, it moves.
    set(&model, Some("ensemblr"), ConnectorSetting::AskFirst, cx);
    assert_eq!(
        effective(&model, "ensemblr", cx),
        ConnectorSetting::AskFirst
    );
}

#[gpui::test]
fn a_computer_that_never_ran_ensemblr_shows_neither_its_connector_nor_its_bridge(
    cx: &mut TestAppContext,
) {
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("connectors") => {
            let mut report = report();
            report["ensemblr"] = json!({"state": {"kind": "not_installed"}});
            json!({"ok": {"type": "connectors", "report": report}})
        }
        _ => refused("unsupported", "not in this test"),
    });
    let (_app, model, _runtime) = loaded(&fake, Target::Scope(ConnectorScope::Defaults), cx);

    model.read_with(cx, |model, _| {
        let shown = model.shown().unwrap();
        let names: Vec<&str> = shown
            .connectors
            .iter()
            .map(|info| info.name.as_str())
            .collect();
        assert_eq!(names, vec![SLACK]);
        assert_eq!(shown.ensemblr, None);
    });
}
