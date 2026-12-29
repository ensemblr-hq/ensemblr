//! The runs dialog's list never reads for ever: with no daemon to ask it says
//! so, and it is read again for another Machine and when the runner is back.

use ensemblr_client::{ClientError, FleetList, FleetMember, FleetView, ListenSetting, SocketDial};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::paths::Places;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use super::{asked, connected, listed, name, run_json, to_json, with_latest};
use crate::model::Connection;
use crate::model::automation_machines::testing::{env, host, key, named};
use crate::model::automations::testing::{list, view};
use crate::model::environment::UNKNOWN;
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::automations::{Automations, RunsState};
use crate::state::fake_daemon::{FakeDaemon, done, gate, subscribed, wait_until};
use crate::strings::failures;

/// The daemon's answer of one page holding the run `id`.
fn page(id: u128) -> Value {
    json!({"ok": {"type": "automation", "answer": "runs", "runs": [run_json(id)], "next": null}})
}

/// The list's state, when a dialog is open.
fn state(automations: &Entity<Automations>, cx: &mut TestAppContext) -> Option<RunsState> {
    automations.read_with(cx, |this, _| this.runs().map(|open| open.state.clone()))
}

/// Opens the runs of `nightly` and waits for their answer.
fn opened(automations: &Entity<Automations>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    automations.update(cx, |this, cx| this.show_runs(name("nightly"), cx));
    wait_until(cx, |cx| {
        matches!(state(automations, cx), Some(RunsState::Shown(_)))
    });
}

/// Brings this Machine's lost connection back, as the app hears it.
fn reconnect(app: &Entity<AppState>, cx: &mut TestAppContext) {
    app.update(cx, |app, cx| {
        let slot = app.environments.slot_of(UNKNOWN).expect("this Machine");
        let own = app.environments.slot_mut(slot).expect("its connection");
        own.connection = Connection::Ready;
        app.environments_changed();
        cx.notify();
    });
}

/// A daemon that lists `nightly` and answers a page of runs.
fn answering_runs(request: &Value) -> Value {
    match request["op"].as_str() {
        Some("runs") => page(7),
        _ => listed(&list(vec![with_latest(7)], false)),
    }
}

#[gpui::test]
fn runs_asked_with_no_daemon_to_ask_say_it_is_not_connected(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::offline());
    let automations = cx.new(|cx| Automations::new(app, Some(project_id(1)), cx));

    automations.update(cx, |this, cx| this.show_runs(name("nightly"), cx));

    assert_eq!(
        state(&automations, cx),
        Some(RunsState::Failed(failures::of(&ClientError::Disconnected)))
    );
}

#[gpui::test]
fn a_failure_is_not_left_up_while_the_next_read_is_on_its_way(cx: &mut TestAppContext) {
    let (_release, hold) = gate();
    let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (_runtime, _fake, _app, automations) = connected(
        move |request| {
            if request["op"] != "runs" {
                return listed(&list(vec![with_latest(7)], false));
            }
            if reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                return json!({"err": {"code": "automation", "problem": "store_failed"}});
            }
            hold();
            page(7)
        },
        cx,
    );
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });
    automations.update(cx, |this, cx| this.show_runs(name("nightly"), cx));
    wait_until(cx, |cx| {
        matches!(state(&automations, cx), Some(RunsState::Failed(_)))
    });

    automations.update(cx, |this, cx| this.show_runs(name("nightly"), cx));

    assert_eq!(state(&automations, cx), Some(RunsState::Reading));
}

#[gpui::test]
fn a_runner_that_comes_back_reads_the_open_runs_again(cx: &mut TestAppContext) {
    let (_runtime, fake, app, automations) = connected(answering_runs, cx);
    opened(&automations, cx);
    app.update(cx, |app, cx| app.lose_environment(UNKNOWN, cx));

    reconnect(&app, cx);

    wait_until(cx, |_| asked(&fake, "runs").len() == 2);
}

/// A daemon that holds `concierge` as Project `n`, says Machine `selected` runs
/// automations, and keeps one run of `nightly`.
fn holding(n: u128, this: u8, selected: u8) -> FakeDaemon {
    let mut held = project(n, "concierge");
    held.origin = Some("github.com/acme/concierge".to_owned());
    let mut declared = list(
        vec![view("nightly", "just nightly", AutomationState::On)],
        false,
    );
    declared.project = project_id(n);
    let mut word = to_json(host(this, Some(named(selected, "Studio")), Vec::new()));
    word["type"] = json!("automation");
    word["answer"] = json!("host");
    let triage = to_json(workspace(n, n, "triage"));
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([to_json(&held)]), &json!([triage])),
        Some("automation") => match request["op"].as_str() {
            Some("host") => json!({"ok": word}),
            Some("runs") => page(n),
            Some("overview") => json!({"ok": {
                "type": "automation", "answer": "overview", "projects": [to_json(&declared)],
            }}),
            _ => listed(&declared),
        },
        _ => done(),
    })
}

/// This Machine and Studio in one Fleet, the app connected to both, with
/// automations of this Machine's clone, run by `default`.
struct Rig {
    _runtime: tokio::runtime::Runtime,
    _own: FakeDaemon,
    studio: FakeDaemon,
    app: Entity<AppState>,
    automations: Entity<Automations>,
}

/// [`Rig`] with Machine `selected` running automations.
fn two_machines(selected: u8, cx: &mut TestAppContext) -> Rig {
    FakeDaemon::allow(cx);
    let (own, studio) = (holding(1, 1, selected), holding(2, 2, selected));
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join(format!("ensemblr-app-test-automation-runs-{selected}"));
    let places = Places {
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
    let me = member(1, UNKNOWN, "Laptop");
    let fleet = FleetView {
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
    let route = std::sync::Arc::new(SocketDial {
        socket: studio.socket().to_path_buf(),
    });
    app.update(cx, |app, cx| {
        app.set_fleet_for_test(fleet, cx);
        app.add_dialed(env(2), "Studio", route, cx);
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store().project(project_id(1)).is_some()
                && app.store_for(env(2)).is_some_and(|store| {
                    store.projects().count() == 1 && store.automation_host.is_some()
                })
                && app
                    .store_for(UNKNOWN)
                    .is_some_and(|store| store.automation_host.is_some())
        })
    });
    let automations = cx.new(|cx| Automations::new(app.clone(), Some(project_id(1)), cx));
    Rig {
        _runtime: runtime,
        _own: own,
        studio,
        app,
        automations,
    }
}

#[gpui::test]
fn another_machine_becoming_the_runner_reads_the_asked_runs_there(cx: &mut TestAppContext) {
    let rig = two_machines(1, cx);
    let automations = &rig.automations;
    opened(automations, cx);
    let mut word = host(1, Some(named(2, "Studio")), Vec::new());
    word.environment = UNKNOWN;

    rig.app
        .update(cx, |app, cx| app.take_automation_host(UNKNOWN, word, cx));

    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.project() == Some(project_id(2)))
    });
    let open = automations.read_with(cx, |this, _| this.runs().map(|open| open.automation));
    assert_eq!(open, Some(name("nightly")));
    wait_until(cx, |cx| {
        matches!(state(automations, cx), Some(RunsState::Shown(_)))
    });
    assert_eq!(asked(&rig.studio, "runs").len(), 1);
}

#[gpui::test]
fn the_runners_workspaces_are_still_named_while_it_is_away(cx: &mut TestAppContext) {
    let rig = two_machines(2, cx);
    let automations = &rig.automations;
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.project() == Some(project_id(2)))
    });
    opened(automations, cx);
    let mut heard = list(vec![with_latest(7)], false);
    heard.project = project_id(2);

    rig.app.update(cx, |app, cx| {
        app.take_automation_overview(env(2), None, vec![heard], cx);
        app.lose_environment(env(2), cx);
    });

    let named = automations.read_with(cx, |this, cx| {
        this.workspace(workspace_id(2), cx)
            .map(|held| held.name.as_str().to_owned())
    });
    assert_eq!(named.as_deref(), Some("triage"));
}
