//! Confirming turns the switches on the chosen Machine and then selects it; a
//! refused switch selects nothing.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_client::AutomationList;
use ensemblr_core::automation::state::AutomationState;
use gpui::{AppContext as _, TestAppContext};
use serde_json::{Value, json};

use super::{ChooseMachine, Loaded};
use crate::model::automation_machines::choice::{Repo, Survey, plan};
use crate::model::automations::testing::{list, view};
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

#[gpui::test]
fn a_failed_enable_selects_nothing(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => {
            subscribed(&json!([to_json(project(1, "website"))]), &json!([]))
        }
        Some("automation") => match request["op"].as_str() {
            Some("overview") => json!({"ok": {
                "type": "automation", "answer": "overview", "projects": [],
            }}),
            _ => json!({"err": {"code": "automation", "problem": "store_failed"}}),
        },
        _ => done(),
    });
    let runtime = runtime::start().expect("a runtime");
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-choose-machine");
    let places = ensemblr_core::paths::Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().projects().count() == 1)
    });
    let env = crate::model::environment::UNKNOWN;
    let me = ensemblr_client::FleetMember {
        key: ensemblr_core::fleet::MachineKey([1; 32]),
        environment: env,
        name: "Laptop".to_owned(),
        added_by: ensemblr_core::fleet::MachineKey([1; 32]),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 7800,
    };
    let view_of_fleet = ensemblr_client::FleetView {
        me: Some(me.clone()),
        list: ensemblr_client::FleetList {
            members: [(me.key, me)].into_iter().collect(),
            ..ensemblr_client::FleetList::default()
        },
        listening: Vec::new(),
        setting: ensemblr_client::ListenSetting::default(),
        listen_problem: None,
    };
    app.update(cx, |app, cx| app.set_fleet_for_test(view_of_fleet, cx));
    let target = Survey {
        env,
        repos: vec![Repo {
            project: project_id(1),
            key: "website".to_owned(),
            label: "website".to_owned(),
        }],
        lists: vec![AutomationList {
            project: project_id(1),
            ..list(
                vec![view("audit", "just audit", AutomationState::Off)],
                false,
            )
        }],
    };
    let planned = plan(&target, &[], None);
    let name = planned.offers[0].automations[0].view.name;
    let planned = planned.ticked(project_id(1), name, true);
    let dialog = cx.new(|cx| ChooseMachine::new(app, env, cx));
    wait_until(cx, |cx| {
        dialog.read_with(cx, |dialog, _| matches!(dialog.loaded, Loaded::Read(_)))
    });
    dialog.update(cx, |dialog, cx| {
        dialog.shows(Loaded::Read(planned), None, cx);
    });

    let answer = dialog.update(cx, ChooseMachine::confirm);
    let refused = cx.executor().spawn(answer);
    let outcome = Rc::new(RefCell::new(None));
    let seen = Rc::clone(&outcome);
    cx.spawn(|_| async move {
        *seen.borrow_mut() = Some(refused.await);
    })
    .detach();
    wait_until(cx, |_| outcome.borrow().is_some());

    assert!(matches!(*outcome.borrow(), Some(Err(_))));
    let ops: Vec<Value> = fake.requests("automation");
    assert!(ops.iter().any(|request| request["op"] == "enable"));
    assert!(ops.iter().all(|request| request["op"] != "select_machine"));
}
