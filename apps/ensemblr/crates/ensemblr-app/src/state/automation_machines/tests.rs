//! Two Machines of a Fleet, each with a fake daemon: what goes to which, and
//! that a pushed selection moves the page to the new runner.

use std::sync::Arc;

use ensemblr_client::{
    AutomationList, FleetList, FleetMember, FleetView, ListenSetting, SocketDial, WorkspacesEvent,
};
use ensemblr_core::automation::declaration::Shown;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::{AutomationName, ProjectId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use crate::model::automation_machines::testing::{env, host, key, named};
use crate::model::automations::testing::{list, view};
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::automations::Automations;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

/// The other Environment's id, which the Fleet lists as Studio.
const STUDIO: u8 = 2;

fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

/// Project `n`'s clone of `github.com/acme/website`.
fn clone_of(n: u128) -> Value {
    let mut project = project(n, "website");
    project.origin = Some("github.com/acme/website".to_owned());
    to_json(project)
}

/// The nightly automation of Project `n`, off.
fn nightly(n: u128) -> AutomationList {
    AutomationList {
        project: project_id(n),
        ..list(
            vec![view("nightly", "just nightly", AutomationState::Off)],
            false,
        )
    }
}

/// An automation answer of the `answer` kind carrying `fields`.
fn answered(answer: &str, fields: &Value) -> Value {
    let mut body = fields.clone();
    body["type"] = json!("automation");
    body["answer"] = json!(answer);
    json!({"ok": body})
}

/// A daemon holding Project `n`, answering as one of a Fleet with Studio
/// selected.
fn daemon(n: u8) -> FakeDaemon {
    let words = answered(
        "host",
        &to_json(host(n, Some(named(STUDIO, "Studio")), Vec::new())),
    );
    let listed = answered("listed", &to_json(nightly(u128::from(n))));
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([clone_of(u128::from(n))]), &json!([])),
        Some("automation") => match request["op"].as_str() {
            Some("host" | "set_limit") => words.clone(),
            Some("enable") => answered(
                "enabled",
                &json!({"automation": to_json(view("nightly", "just nightly", AutomationState::On))}),
            ),
            _ => listed.clone(),
        },
        _ => done(),
    })
}

/// The Fleet of Machine 1, this one, and Studio.
fn fleet() -> FleetView {
    let member = |n: u8, name: &str| FleetMember {
        key: key(n),
        environment: env(n),
        name: name.to_owned(),
        added_by: key(1),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 7800,
    };
    let own = FleetMember {
        environment: crate::model::environment::UNKNOWN,
        ..member(1, "Laptop")
    };
    FleetView {
        me: Some(own.clone()),
        list: FleetList {
            members: [own, member(STUDIO, "Studio")]
                .into_iter()
                .map(|member| (member.key, member))
                .collect(),
            ..FleetList::default()
        },
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    }
}

/// An app on this Machine's daemon with Studio's beside it, both heard from.
struct Two {
    _runtime: tokio::runtime::Runtime,
    own: FakeDaemon,
    studio: FakeDaemon,
    app: Entity<AppState>,
}

fn two(cx: &mut TestAppContext) -> Two {
    FakeDaemon::allow(cx);
    let (own, studio) = (daemon(1), daemon(STUDIO));
    let runtime = runtime::start().expect("a runtime");
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join(format!(
        "ensemblr-app-test-automation-machines-{}",
        std::process::id()
    ));
    let places = ensemblr_core::paths::Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: own.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    let dial = Arc::new(SocketDial {
        socket: studio.socket().to_path_buf(),
    });
    app.update(cx, |app, cx| {
        app.fleet.view = Some(fleet());
        app.add_dialed(env(STUDIO), "Studio", dial, cx);
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            let heard = |env| {
                app.store_for(env)
                    .is_some_and(|store| store.automation_host.is_some())
            };
            heard(env(STUDIO)) && heard(app.environments.own_key())
        })
    });
    Two {
        _runtime: runtime,
        own,
        studio,
        app,
    }
}

/// The requests of `op` a daemon got.
fn asked(daemon: &FakeDaemon, op: &str) -> Vec<Value> {
    daemon
        .requests("automation")
        .into_iter()
        .filter(|request| request["op"] == op)
        .collect()
}

fn page(two: &Two, project: ProjectId, cx: &mut TestAppContext) -> Entity<Automations> {
    let app = two.app.clone();
    cx.new(|cx| Automations::new(app, Some(project), cx))
}

#[gpui::test]
fn enabling_goes_to_the_selected_machines_daemon(cx: &mut TestAppContext) {
    let two = two(cx);
    let automations = page(&two, project_id(1), cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    automations.read_with(cx, |this, _| {
        assert_eq!(this.project(), Some(project_id(u128::from(STUDIO))));
    });

    automations.update(cx, |this, cx| {
        let shown = Shown::Command {
            command: "just nightly".to_owned(),
        };
        this.enable(
            AutomationName::new("nightly").expect("a valid name"),
            shown,
            cx,
        );
    });

    wait_until(cx, |_| !asked(&two.studio, "enable").is_empty());
    assert_eq!(asked(&two.own, "enable"), Vec::<Value>::new());
}

#[gpui::test]
fn the_limit_goes_to_its_own_machine(cx: &mut TestAppContext) {
    let two = two(cx);

    let asked_for = two.app.update(cx, |app, cx| {
        app.set_automation_limit(env(STUDIO), PickupLimit::new(6), cx)
    });
    wait_until(cx, |_| !asked(&two.studio, "set_limit").is_empty());

    assert_eq!(asked(&two.studio, "set_limit")[0]["limit"], 6);
    assert_eq!(asked(&two.own, "set_limit"), Vec::<Value>::new());
    drop(asked_for);
}

#[gpui::test]
fn a_pushed_selection_moves_the_rows_to_the_new_runner(cx: &mut TestAppContext) {
    let two = two(cx);
    let automations = page(&two, project_id(1), cx);
    let here = host(1, Some(named(1, "Laptop")), Vec::new());
    let here = ensemblr_client::AutomationHost {
        selected: here
            .selected
            .clone()
            .map(|selected| ensemblr_client::MachineRef {
                environment: crate::model::environment::UNKNOWN,
                ..selected
            }),
        ..here
    };

    two.app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::AutomationHostChanged(Box::new(here))),
            cx,
        );
    });

    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.project() == Some(project_id(1)))
    });
    automations.read_with(cx, |this, _| {
        assert_eq!(
            this.runner().map(|runner| runner.name.as_str()),
            Some("Laptop")
        );
    });
}

#[gpui::test]
fn clones_are_matched_by_origin(cx: &mut TestAppContext) {
    let two = two(cx);

    two.app.read_with(cx, |app, _| {
        let projects: Vec<Option<ProjectId>> = app
            .automation_machines(Some(project_id(1)))
            .into_iter()
            .map(|machine| machine.checkout.map(|checkout| checkout.project))
            .collect();
        assert_eq!(projects, [Some(project_id(1)), Some(project_id(2))]);
    });
}

#[gpui::test]
fn the_notice_shows_once(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let two = two(cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let marker = two.app.read_with(window, |app, _| {
        app.places
            .as_ref()
            .map(|places| places.app_layout().with_file_name(super::NOTICED))
    });
    let _stale = marker.map(std::fs::remove_file);
    let stopped = |limit| ensemblr_client::AutomationHost {
        needs_selection: true,
        limit: PickupLimit::new(limit),
        ..host(1, None, Vec::new())
    };

    for limit in [1, 2] {
        two.app.update(window, |app, cx| {
            let event = WorkspacesEvent::AutomationHostChanged(Box::new(stopped(limit)));
            app.receive(Feed::Event(event), cx);
        });
        window.run_until_parked();
    }

    let notes = window.update(|window, cx| {
        use gpui_component::WindowExt as _;
        window.notifications(cx).len()
    });
    assert_eq!(notes, 1);
}
