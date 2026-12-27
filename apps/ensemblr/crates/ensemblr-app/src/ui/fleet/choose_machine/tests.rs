//! Which Machines tick the dialog's boxes, and that confirming turns the
//! switches on the chosen Machine and then selects it; a refused switch selects
//! nothing and is read again.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use ensemblr_client::{
    AutomationList, AutomationView, FleetList, FleetMember, FleetView, ListenSetting, MachineRef,
    SocketDial,
};
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::{AutomationName, EnvironmentId, ProjectId};
use gpui::{AppContext as _, Entity, SharedString, TestAppContext};
use serde_json::{Value, json};

use super::work::SURVEY_DEADLINE;
use super::{ChooseMachine, Loaded};
use crate::model::automation_machines::choice::{Plan, Repo, Survey, plan};
use crate::model::automation_machines::testing::{env, host, key, named};
use crate::model::automations::testing::{list, view};
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, gate, subscribed, wait_until};

/// `value` as JSON; panics when it can't be.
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
    let me = FleetMember {
        key: ensemblr_core::fleet::MachineKey([1; 32]),
        environment: env,
        name: "Laptop".to_owned(),
        added_by: ensemblr_core::fleet::MachineKey([1; 32]),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 7800,
    };
    let view_of_fleet = FleetView {
        me: Some(me.clone()),
        list: FleetList {
            members: [(me.key, me)].into_iter().collect(),
            ..FleetList::default()
        },
        listening: Vec::new(),
        setting: ListenSetting::default(),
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

    let outcome = confirm(&dialog, cx);

    assert!(outcome.is_err());
    let ops: Vec<Value> = fake.requests("automation");
    assert!(ops.iter().any(|request| request["op"] == "enable"));
    assert!(ops.iter().all(|request| request["op"] != "select_machine"));
}

/// The Machines the dialog is read over: this one (the target of most tests)
/// and Studio, with a fake daemon each.
struct Rig {
    _runtime: tokio::runtime::Runtime,
    own: FakeDaemon,
    /// Studio's daemon, kept answering while the rig lives.
    _studio: FakeDaemon,
    app: Entity<AppState>,
}

/// The id of this Machine's Environment.
const HERE: EnvironmentId = crate::model::environment::UNKNOWN;

/// Studio's answer to an overview of the Projects in `lists`.
fn overview(lists: &[AutomationList]) -> Value {
    json!({"ok": {"type": "automation", "answer": "overview", "projects": to_json(lists)}})
}

/// A daemon's word that `selected` runs automations.
fn hosting(selected: Option<MachineRef>) -> Value {
    let mut answer = to_json(host(1, selected, Vec::new()));
    answer["type"] = json!("automation");
    answer["answer"] = json!("host");
    json!({"ok": answer})
}

/// A fake daemon holding the repositories `names` as Projects 1, 2 and so on,
/// answering each automation request with what `answer` says.
fn holding(
    names: &'static [&'static str],
    answer: impl Fn(&Value) -> Value + Send + Sync + 'static,
) -> FakeDaemon {
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => {
            let projects: Vec<Value> = (1..)
                .zip(names)
                .map(|(n, name)| {
                    let mut project = project(n, name);
                    project.origin = Some(format!("github.com/acme/{name}"));
                    to_json(project)
                })
                .collect();
            subscribed(&json!(projects), &json!([]))
        }
        Some("automation") => answer(request),
        _ => done(),
    })
}

/// The Fleet of this Machine and Studio, with `others` dialed beside them.
fn rig(
    own: FakeDaemon,
    studio: FakeDaemon,
    outside: &[&FakeDaemon],
    cx: &mut TestAppContext,
) -> Rig {
    let runtime = runtime::start().expect("a runtime");
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join(format!(
        "ensemblr-app-test-choose-rig-{}",
        std::process::id()
    ));
    let places = ensemblr_core::paths::Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: own.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    let member = |n: u8, environment, name: &str| FleetMember {
        key: key(n),
        environment,
        name: name.to_owned(),
        added_by: key(1),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 7800,
    };
    let me = member(1, HERE, "Laptop");
    let view_of_fleet = FleetView {
        me: Some(me.clone()),
        list: FleetList {
            members: [me, member(2, env(2), "Studio")]
                .into_iter()
                .map(|member| (member.key, member))
                .collect(),
            ..FleetList::default()
        },
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    };
    let dialed: Vec<(EnvironmentId, PathBuf)> = std::iter::once((env(2), studio.socket()))
        .chain(
            (3..)
                .zip(outside)
                .map(|(n, daemon)| (env(n), daemon.socket())),
        )
        .map(|(env, socket)| (env, socket.to_path_buf()))
        .collect();
    app.update(cx, |app, cx| {
        app.set_fleet_for_test(view_of_fleet, cx);
        for (env, socket) in &dialed {
            app.add_dialed(
                *env,
                "Studio",
                Arc::new(SocketDial {
                    socket: socket.clone(),
                }),
                cx,
            );
        }
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.ready_clients().len() == dialed.len() + 1
                && dialed.iter().all(|(env, _)| {
                    app.store_for(*env)
                        .is_some_and(|store| store.projects().count() > 0)
                })
                && app.store().projects().count() > 0
                && app
                    .store_for(HERE)
                    .is_some_and(|store| store.automation_host.is_some())
        })
    });
    Rig {
        _runtime: runtime,
        own,
        _studio: studio,
        app,
    }
}

/// The dialog for `target` once its reads are over.
fn read(rig: &Rig, target: EnvironmentId, cx: &mut TestAppContext) -> Entity<ChooseMachine> {
    let app = rig.app.clone();
    let dialog = cx.new(|cx| ChooseMachine::new(app, target, cx));
    wait_until(cx, |cx| {
        dialog.read_with(cx, |dialog, _| !matches!(dialog.loaded, Loaded::Reading))
    });
    dialog
}

/// The plan `dialog` shows.
fn shown(dialog: &Entity<ChooseMachine>, cx: &mut TestAppContext) -> Plan {
    dialog.read_with(cx, |dialog, _| match &dialog.loaded {
        Loaded::Read(plan) => plan.clone(),
        other => panic!("no plan: {other:?}"),
    })
}

/// Project `n`'s list of `automations`.
fn list_of(n: u128, automations: Vec<AutomationView>) -> AutomationList {
    AutomationList {
        project: project_id(n),
        ..list(automations, false)
    }
}

/// The automation `audit`, in `state`.
fn audit(state: AutomationState) -> AutomationView {
    view("audit", "just audit", state)
}

/// Whether the plan of `dialog` ticks Project 1's first automation.
fn ticks(dialog: &Entity<ChooseMachine>, cx: &mut TestAppContext) -> bool {
    shown(dialog, cx).offers[0].automations[0].ticked
}

/// A daemon that declares `audit` in `state` and says Studio is `selected` or
/// nothing is.
fn declaring(state: AutomationState, selected: bool) -> FakeDaemon {
    let lists = overview(&[list_of(1, vec![audit(state)])]);
    let words = hosting(selected.then(|| named(2, "Studio")));
    holding(&["website"], move |request| match request["op"].as_str() {
        Some("host") => words.clone(),
        _ => lists.clone(),
    })
}

#[gpui::test]
fn a_machine_outside_the_fleet_ticks_nothing(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let outside = declaring(AutomationState::On, false);
    let rig = rig(
        declaring(AutomationState::Off, false),
        declaring(AutomationState::Off, false),
        &[&outside],
        cx,
    );

    let dialog = read(&rig, HERE, cx);

    assert!(!ticks(&dialog, cx));
    assert!(
        outside
            .requests("automation")
            .iter()
            .all(|request| request["op"] != "overview")
    );
}

#[gpui::test]
fn a_member_that_runs_it_ticks_the_box_while_nothing_is_selected(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let rig = rig(
        declaring(AutomationState::Off, false),
        declaring(AutomationState::On, false),
        &[],
        cx,
    );

    let dialog = read(&rig, HERE, cx);

    assert!(ticks(&dialog, cx));
    assert!(!shown(&dialog, cx).unread);
}

#[gpui::test]
fn a_selected_machine_that_refuses_the_read_is_said_unread(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let words = hosting(Some(named(2, "Studio")));
    let studio = holding(&["website"], move |request| match request["op"].as_str() {
        Some("host") => words.clone(),
        _ => json!({"err": {"code": "automation", "problem": "store_failed"}}),
    });
    let rig = rig(declaring(AutomationState::Off, true), studio, &[], cx);

    let dialog = read(&rig, HERE, cx);

    assert!(shown(&dialog, cx).unread);
    assert!(!ticks(&dialog, cx));
}

#[gpui::test]
fn a_silent_machine_is_left_out_after_the_deadline(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (_never, hold) = gate();
    let words = hosting(Some(named(2, "Studio")));
    let studio = holding(&["website"], move |request| {
        if request["op"] == "overview" {
            hold();
        }
        words.clone()
    });
    let rig = rig(declaring(AutomationState::Off, true), studio, &[], cx);
    let app = rig.app.clone();
    let dialog = cx.new(|cx| ChooseMachine::new(app, HERE, cx));
    wait_until(cx, |cx| {
        dialog.read_with(cx, |dialog, _| dialog.answered == 1)
    });

    cx.executor().advance_clock(SURVEY_DEADLINE);
    cx.run_until_parked();

    assert!(shown(&dialog, cx).unread);
    assert!(!ticks(&dialog, cx));
}

#[gpui::test]
fn a_target_that_is_not_in_the_fleet_reads_nothing(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let outsider = declaring(AutomationState::On, false);
    let rig = rig(
        declaring(AutomationState::Off, false),
        declaring(AutomationState::On, false),
        &[&outsider],
        cx,
    );

    let dialog = read(&rig, env(3), cx);

    dialog.read_with(cx, |dialog, _| {
        assert!(matches!(dialog.loaded, Loaded::Failed));
    });
    assert_eq!(turned(&outsider, "overview"), []);
}

/// The automation `implement` running `command`, in `state`.
fn implement(command: &str, state: AutomationState) -> AutomationView {
    view("implement", command, state)
}

/// What this Machine's daemon declares after `enabled` switches were turned on:
/// website's `implement` changes its command once docs' was turned on.
fn after(enabled: usize) -> Value {
    let (docs, website) = match enabled {
        0 => (
            implement("just implement", AutomationState::Off),
            implement("just implement", AutomationState::Off),
        ),
        _ => (
            implement("just implement", AutomationState::On),
            implement("just implement --fast", AutomationState::Off),
        ),
    };
    overview(&[
        list_of(1, vec![website, audit(AutomationState::On)]),
        list_of(2, vec![docs]),
    ])
}

/// The Project id and automation of each `op` request `daemon` got.
fn turned(daemon: &FakeDaemon, op: &str) -> Vec<(Value, Value)> {
    daemon
        .requests("automation")
        .into_iter()
        .filter(|request| request["op"] == op)
        .map(|request| (request["project"].clone(), request["automation"].clone()))
        .collect()
}

#[gpui::test]
fn a_refused_switch_is_read_again_with_the_users_other_ticks(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let enabled = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&enabled);
    let own = holding(&["website", "docs"], move |request| {
        match request["op"].as_str() {
            Some("overview") => after(count.load(Ordering::SeqCst)),
            Some("host") => hosting(None),
            Some("enable") if count.fetch_add(1, Ordering::SeqCst) > 0 => json!({"err": {
                "code": "automation", "problem": "command_changed", "automation": "implement",
            }}),
            Some("enable") => json!({"ok": {
                "type": "automation", "answer": "enabled",
                "automation": to_json(implement("just implement", AutomationState::On)),
            }}),
            Some("disable") => json!({"ok": {
                "type": "automation", "answer": "disabled",
                "automation": to_json(implement("just implement", AutomationState::Off)),
            }}),
            _ => hosting(Some(named(1, "Laptop"))),
        }
    });
    let studio = holding(&["website"], |_| overview(&[]));
    let rig = rig(own, studio, &[], cx);
    let dialog = read(&rig, HERE, cx);
    let (website, docs) = (project_id(1), project_id(2));
    let (job, audit) = (name("implement"), name("audit"));
    let plan = shown(&dialog, cx)
        .ticked(website, job, true)
        .ticked(docs, job, true)
        .ticked(website, audit, false);
    dialog.update(cx, |dialog, cx| dialog.shows(Loaded::Read(plan), None, cx));

    assert_eq!(confirm(&dialog, cx), Ok(false));
    wait_until(cx, |cx| {
        dialog.read_with(cx, |dialog, _| matches!(dialog.loaded, Loaded::Read(_)))
    });

    let reread = shown(&dialog, cx);
    let boxes: Vec<(ProjectId, String, bool, bool)> = reread
        .offers
        .iter()
        .flat_map(|offer| {
            offer.automations.iter().map(|offered| {
                (
                    offer.project,
                    offered.view.name.to_string(),
                    offered.on,
                    offered.ticked,
                )
            })
        })
        .collect();
    assert_eq!(
        boxes,
        [
            (docs, "implement".to_owned(), true, true),
            (website, "implement".to_owned(), false, false),
            (website, "audit".to_owned(), true, false),
        ]
    );
    dialog.read_with(cx, |dialog, _| {
        assert_eq!(dialog.changed, Some((website, job)));
    });
    let plan = reread.ticked(docs, job, false);
    dialog.update(cx, |dialog, cx| dialog.shows(Loaded::Read(plan), None, cx));

    assert_eq!(confirm(&dialog, cx), Ok(true));

    assert_eq!(
        turned(&rig.own, "disable"),
        [
            (to_json(docs), json!("implement")),
            (to_json(website), json!("audit")),
        ]
    );
    assert_eq!(
        turned(&rig.own, "enable").len(),
        2,
        "nothing is turned on again"
    );
    assert_eq!(turned(&rig.own, "select_machine").len(), 1);
}

/// The name `text`; panics when it isn't valid.
fn name(text: &str) -> AutomationName {
    AutomationName::new(text).expect("a valid name")
}

/// Confirms `dialog` and waits for what that comes to.
fn confirm(dialog: &Entity<ChooseMachine>, cx: &mut TestAppContext) -> Result<bool, SharedString> {
    let answer = dialog.update(cx, ChooseMachine::confirm);
    let outcome = Rc::new(RefCell::new(None));
    let seen = Rc::clone(&outcome);
    cx.spawn(|_| async move {
        *seen.borrow_mut() = Some(answer.await);
    })
    .detach();
    wait_until(cx, |_| outcome.borrow().is_some());
    outcome.borrow_mut().take().expect("an outcome")
}

#[test]
fn what_is_approved_says_that_a_pickup_batches() {
    let block = |batch| Action::Pickup {
        issues: "Ready".to_owned(),
        prompt: "/go".to_owned(),
        max_active: PickupLimit::DEFAULT,
        batch,
    };
    let facts = |batch| {
        let view = AutomationView {
            action: block(batch),
            ..audit(AutomationState::Off)
        };
        super::facts_of(&view).0
    };

    assert!(facts(true).contains(crate::strings::pickup::BATCHED.get()));
    assert!(!facts(false).contains(crate::strings::pickup::BATCHED.get()));
}
