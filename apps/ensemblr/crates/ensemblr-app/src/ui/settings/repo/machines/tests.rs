//! A Machine outside the Fleet is asked for its list once while it answers,
//! and again once its connection came back.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ensemblr_client::{
    FleetList, FleetMember, FleetView, ListenSetting, SocketDial, WorkspacesEvent,
};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::paths::Places;
use gpui::{AppContext as _, TestAppContext};
use serde_json::{Value, json};

use super::MachinesSection;
use crate::model::automation_machines::testing::{env, host, key, named};
use crate::model::automations::testing::{list, view};
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::automations::Automations;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

/// `value` as JSON; panics when it can't be.
fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

/// Project `n`'s clone of the repository, as a subscription starts from.
fn cloned(n: u128) -> Value {
    let mut project = project(n, "website");
    project.origin = Some("github.com/acme/website".to_owned());
    subscribed(&json!([to_json(project)]), &json!([]))
}

/// The answer to a list of Project `n`'s automations.
fn listed(n: u128) -> Value {
    let mut answer = list(
        vec![view("nightly", "just nightly", AutomationState::On)],
        false,
    );
    answer.project = project_id(n);
    let mut answer = to_json(answer);
    answer["type"] = json!("automation");
    answer["answer"] = json!("listed");
    json!({"ok": answer})
}

/// The daemon of this Machine, the only member of its Fleet.
fn own() -> FakeDaemon {
    let mut words = to_json(host(1, Some(named(1, "Laptop")), Vec::new()));
    words["type"] = json!("automation");
    words["answer"] = json!("host");
    let words = json!({"ok": words});
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => cloned(1),
        Some("automation") => match request["op"].as_str() {
            Some("host") => words.clone(),
            _ => listed(1),
        },
        _ => done(),
    })
}

/// A daemon outside the Fleet that refuses the first read of its list.
fn outside() -> FakeDaemon {
    let reads = AtomicUsize::new(0);
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => cloned(2),
        Some("automation") if request["op"] == "list" => {
            if reads.fetch_add(1, Ordering::SeqCst) == 0 {
                json!({"err": {"code": "automation", "problem": "store_failed"}})
            } else {
                listed(2)
            }
        }
        _ => done(),
    })
}

#[gpui::test]
fn a_refused_read_is_made_again_only_once_the_machine_came_back(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (own, outside) = (own(), outside());
    let runtime = runtime::start().expect("a runtime");
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join(format!(
        "ensemblr-app-test-machines-section-{}",
        std::process::id()
    ));
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: own.socket().to_path_buf(),
    };
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    let me = FleetMember {
        key: key(1),
        environment: crate::model::environment::UNKNOWN,
        name: "Laptop".to_owned(),
        added_by: key(1),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 7800,
    };
    let fleet = FleetView {
        me: Some(me.clone()),
        list: FleetList {
            members: [(me.key, me)].into_iter().collect(),
            ..FleetList::default()
        },
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    };
    let dial = Arc::new(SocketDial {
        socket: outside.socket().to_path_buf(),
    });
    app.update(cx, |app, cx| {
        app.set_fleet_for_test(fleet, cx);
        app.add_dialed(env(2), "Box", dial, cx);
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store().project(project_id(1)).is_some()
                && app
                    .store_for(env(2))
                    .is_some_and(|store| store.project(project_id(2)).is_some())
        })
    });
    let held = app.clone();
    let _section = cx.new(|cx| {
        let automations = cx.new(|cx| Automations::new(held.clone(), Some(project_id(1)), cx));
        MachinesSection::new(held, automations, cx)
    });
    let reads = || {
        let sent = outside.requests("automation");
        sent.iter()
            .filter(|request| request["op"] == "list")
            .count()
    };
    wait_until(cx, |_| reads() == 1);

    app.update(cx, |app, cx| {
        let word = host(1, Some(named(1, "Laptop")), Vec::new());
        app.receive(
            Feed::Event(WorkspacesEvent::AutomationHostChanged(Box::new(word))),
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(reads(), 1, "a refusal is not asked again at every change");

    outside.drop_connections();

    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store_for(env(2))
                .is_some_and(|store| store.automations(project_id(2)).is_some())
        })
    });
    assert_eq!(reads(), 2);
}
