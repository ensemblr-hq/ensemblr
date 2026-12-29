//! Two Machines of a Fleet, each with a fake daemon: what goes to which, and
//! that a pushed selection moves the page to the new runner.

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_client::{
    AutomationList, FleetList, FleetMember, FleetView, ForgeInfo, ListenSetting, SocketDial,
    WorkspacesEvent,
};
use ensemblr_core::automation::declaration::Shown;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::forge::{Forge, ForgeCapabilities};
use ensemblr_core::{AutomationName, ProjectId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use crate::model::automation_machines::testing::{env, host, key, named};
use crate::model::automations::testing::{list, view};
use crate::model::workspaces::testing::{project, project_id};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::automations::Automations;
use crate::state::fake_daemon::{FakeDaemon, PATIENCE, done, subscribed, wait_until};
use crate::state::pickup_choices::PickupChoices;

/// The other Environment's id, which the Fleet lists as Studio.
const STUDIO: u8 = 2;

/// `value` as JSON; panics when it can't be.
fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

/// Project `n`'s clone of `github.com/acme/website`.
fn clone_of(n: u128) -> Value {
    let mut project = project(n, "website");
    project.origin = Some("github.com/acme/website".to_owned());
    project.forge = Some(ForgeInfo {
        forge: Forge::Github,
        host: "github.com".to_owned(),
        path: "acme/website".to_owned(),
        web_url: "https://github.com/acme/website".to_owned(),
        capabilities: ForgeCapabilities::default(),
    });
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
    holding(n, None)
}

/// [`daemon`], which holds its answer to a list or a refresh until `held`
/// hears a word, then answers with that word.
fn holding(n: u8, held: Option<Mutex<Receiver<Value>>>) -> FakeDaemon {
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
            _ => match &held {
                Some(held) => held
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .recv_timeout(PATIENCE)
                    .unwrap_or_else(|_| listed.clone()),
                None => listed.clone(),
            },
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

/// [`Two`] Machines, Studio's daemon answering at once.
fn two(cx: &mut TestAppContext) -> Two {
    two_with(daemon(STUDIO), cx)
}

/// [`two`] with `studio` as Studio's daemon.
fn two_with(studio: FakeDaemon, cx: &mut TestAppContext) -> Two {
    two_of(daemon(1), studio, cx)
}

/// [`two`] with `own` as this Machine's daemon and `studio` as Studio's.
///
/// # Arguments
///
/// * `own` - This Machine's fake daemon.
/// * `studio` - Studio's fake daemon.
/// * `cx` - The test's app context.
///
/// # Returns
///
/// The connected app with both daemons.
fn two_of(own: FakeDaemon, studio: FakeDaemon, cx: &mut TestAppContext) -> Two {
    FakeDaemon::allow(cx);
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

/// The automations page of `project` over `two`'s app.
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

/// Pushes this Machine's own word that it was selected.
fn select_this_machine(two: &Two, cx: &mut TestAppContext) {
    let here = host(1, Some(named(1, "Laptop")), Vec::new());
    let here = ensemblr_client::AutomationHost {
        repositories: Vec::new(),
        give_up: Vec::new(),
        selected: here
            .selected
            .clone()
            .map(|selected| ensemblr_client::MachineRef {
                environment: crate::model::environment::UNKNOWN,
                ..selected
            }),
        ..here
    };

    say(two, here, cx);
}

/// Studio's late `answer` to the page's first read arrives after the page
/// moved on to this Machine; the page must keep this Machine's list.
fn a_late_answer_is_dropped(answer: Value, cx: &mut TestAppContext) {
    let (release, held) = mpsc::channel();
    let two = two_with(holding(STUDIO, Some(Mutex::new(held))), cx);
    let automations = page(&two, project_id(1), cx);
    select_this_machine(&two, cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list() == Some(&nightly(1)))
    });

    release.send(answer).expect("Studio is holding the read");

    wait_until(cx, |cx| automations.read_with(cx, |this, _| this.settled()));
    automations.read_with(cx, |this, _| {
        assert_eq!(this.list(), Some(&nightly(1)));
        assert_eq!(this.failure(), None);
    });
}

#[gpui::test]
fn a_late_list_of_the_old_runner_is_dropped(cx: &mut TestAppContext) {
    a_late_answer_is_dropped(
        answered("listed", &to_json(nightly(u128::from(STUDIO)))),
        cx,
    );
}

#[gpui::test]
fn a_late_refusal_of_the_old_runner_is_dropped(cx: &mut TestAppContext) {
    a_late_answer_is_dropped(
        json!({"err": {"code": "automation", "problem": "store_failed"}}),
        cx,
    );
}

#[gpui::test]
fn a_pushed_selection_moves_the_rows_to_the_new_runner(cx: &mut TestAppContext) {
    let two = two(cx);
    let automations = page(&two, project_id(1), cx);

    select_this_machine(&two, cx);

    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.project() == Some(project_id(1)))
    });
    automations.read_with(cx, |this, cx| {
        assert_eq!(
            this.runner(cx).map(|runner| runner.name),
            Some("Laptop".to_owned())
        );
    });
}

/// This Machine's daemon, whose clone of the repository can't be read: it has
/// no `origin`, and its list says so.
fn unreadable() -> FakeDaemon {
    let words = answered(
        "host",
        &to_json(host(1, Some(named(STUDIO, "Studio")), Vec::new())),
    );
    let flagged = AutomationList {
        repository_unreadable: true,
        ..nightly(1)
    };
    let listed = answered("listed", &to_json(flagged));
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => {
            subscribed(&json!([to_json(project(1, "website"))]), &json!([]))
        }
        Some("automation") if request["op"] == "host" => words.clone(),
        Some("automation") => listed.clone(),
        _ => done(),
    })
}

#[gpui::test]
fn a_clone_that_cannot_be_read_says_so_of_the_machine_that_has_it(cx: &mut TestAppContext) {
    let two = two_of(unreadable(), daemon(STUDIO), cx);
    let automations = page(&two, project_id(1), cx);

    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.list().is_some())
    });

    automations.read_with(cx, |this, cx| {
        let told = this.runner(cx).map(|runner| (runner.name, runner.held));
        let held = Some(Held::RepositoryUnreadable);
        assert_eq!(told, Some(("Laptop".to_owned(), held)));
    });
}

#[gpui::test]
fn a_member_goes_by_its_fleet_name_and_this_computer_is_told_apart(cx: &mut TestAppContext) {
    let two = two(cx);

    let names = |app: &AppState| -> Vec<(String, bool)> {
        app.automation_machines(None)
            .into_iter()
            .map(|machine| (machine.name.clone(), machine.is_this_member()))
            .collect()
    };

    two.app.read_with(cx, |app, _| {
        assert_eq!(
            names(app),
            [("Laptop".to_owned(), true), ("Studio".to_owned(), false)]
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

/// Gives the app this Machine's word `said`.
///
/// # Arguments
///
/// * `two` - The app and its two daemons.
/// * `said` - What this Machine's daemon says of the automations' host.
/// * `cx` - The test's app context.
fn say(two: &Two, said: ensemblr_client::AutomationHost, cx: &mut TestAppContext) {
    two.app.update(cx, |app, cx| {
        let event = WorkspacesEvent::AutomationHostChanged(Box::new(said));
        app.receive(Feed::Event(event), cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn changes_from_a_sleeping_machines_pane_go_to_the_newly_selected_one(cx: &mut TestAppContext) {
    let two = two(cx);
    let automations = page(&two, project_id(u128::from(STUDIO)), cx);
    two.app.update(cx, |app, cx| {
        let slot = app.environments.slot_of(env(STUDIO)).expect("it was added");
        app.receive_from(slot, Feed::Event(WorkspacesEvent::Disconnected), cx);
    });
    select_this_machine(&two, cx);
    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| {
            this.project() == Some(project_id(1)) && this.list().is_some()
        })
    });
    automations.read_with(cx, |this, cx| {
        assert_eq!(
            this.runner(cx).map(|runner| runner.name),
            Some("Laptop".to_owned())
        );
    });
    let nightly = || AutomationName::new("nightly").expect("a valid name");

    automations.update(cx, |this, cx| {
        let shown = Shown::Command {
            command: "just nightly".to_owned(),
        };
        this.enable(nightly(), shown, cx);
        this.disable(nightly(), cx);
        this.run_now(nightly(), cx);
    });

    wait_until(cx, |_| {
        ["enable", "disable", "run_now"]
            .into_iter()
            .all(|op| !asked(&two.own, op).is_empty())
    });
    for op in ["enable", "disable", "run_now"] {
        assert_eq!(asked(&two.studio, op), Vec::<Value>::new(), "{op}");
    }
}

/// Pushes this Machine's own word that Studio was selected.
///
/// # Arguments
///
/// * `two` - The app and its two daemons.
/// * `cx` - The test's app context.
fn select_studio(two: &Two, cx: &mut TestAppContext) {
    say(two, host(1, Some(named(STUDIO, "Studio")), Vec::new()), cx);
}

/// A daemon of Studio's that doesn't hold the repository.
///
/// # Returns
///
/// The fake daemon.
fn studio_without_the_repository() -> FakeDaemon {
    let words = answered(
        "host",
        &to_json(host(STUDIO, Some(named(STUDIO, "Studio")), Vec::new())),
    );
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("automation") => words.clone(),
        _ => done(),
    })
}

#[gpui::test]
fn a_move_to_a_runner_without_the_repository_reads_the_panes_list_again(cx: &mut TestAppContext) {
    let (release, held) = mpsc::channel();
    let two = two_of(
        holding(1, Some(Mutex::new(held))),
        studio_without_the_repository(),
        cx,
    );
    select_this_machine(&two, cx);
    let automations = page(&two, project_id(1), cx);
    wait_until(cx, |_| asked(&two.own, "refresh").len() == 1);

    select_studio(&two, cx);
    let mut late = nightly(1);
    late.busy = true;
    for list in [late, nightly(1)] {
        release
            .send(answered("listed", &to_json(list)))
            .expect("this Machine is holding the read");
    }

    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| this.settled() && this.list().is_some())
    });
    assert_eq!(asked(&two.own, "refresh").len(), 2);
    automations.read_with(cx, |this, _| {
        assert_eq!(this.project(), Some(project_id(1)));
        assert_eq!(this.list(), Some(&nightly(1)));
    });
}

#[gpui::test]
fn a_move_to_a_runner_with_a_pushed_list_still_takes_the_read(cx: &mut TestAppContext) {
    let two = two(cx);
    let automations = page(&two, project_id(1), cx);
    let mut pushed = nightly(1);
    pushed.busy = true;
    two.app.update(cx, |app, cx| {
        app.receive(Feed::Event(WorkspacesEvent::AutomationsChanged(pushed)), cx);
    });

    select_this_machine(&two, cx);

    wait_until(cx, |cx| {
        automations.read_with(cx, |this, _| {
            this.project() == Some(project_id(1)) && this.settled()
        })
    });
    automations.read_with(cx, |this, _| assert_eq!(this.list(), Some(&nightly(1))));
}

#[gpui::test]
fn a_pickups_choices_are_read_where_the_shown_list_is(cx: &mut TestAppContext) {
    let two = two(cx);
    let automations = page(&two, project_id(1), cx);
    let app = two.app.clone();
    let _choices = cx.new(|cx| PickupChoices::new(&app, &automations, cx));
    wait_until(cx, |_| !asked(&two.studio, "forge_labels").is_empty());
    assert_eq!(asked(&two.own, "forge_labels"), Vec::<Value>::new());

    select_this_machine(&two, cx);

    wait_until(cx, |_| !asked(&two.own, "forge_labels").is_empty());
    assert_eq!(asked(&two.studio, "forge_labels").len(), 1);
}
