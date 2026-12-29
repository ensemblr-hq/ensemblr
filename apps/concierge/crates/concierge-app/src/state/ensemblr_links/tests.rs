//! The Ensemblr Projects a Project or a Task links, through the model: what
//! the picker offers while Ensemblr runs and while it doesn't, and what a
//! check sends.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use concierge_client::{EnsemblrProjectInfo, TaskInfo, TaskListEvent, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, ProjectId, TaskId};
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use super::{EnsemblrLinksModel, Listing, Owner};
use crate::model::connectors::ensemblr::links::{LinkRow, REFUSED};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::ui::connectors::ensemblr_links::LinkField;

const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000001bb";
const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000cc";

fn project() -> ProjectId {
    PROJECT.parse().unwrap()
}

fn task_id() -> TaskId {
    TASK.parse().unwrap()
}
/// Returns an Ensemblr Project fixture for the supplied identifiers.
fn info(id: &str, name: &str) -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        origin: None,
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

/// The Task in the Project, linking `own` itself.
fn task(own: Vec<EnsemblrProjectInfo>) -> TaskInfo {
    TaskInfo {
        id: task_id(),
        title: Some("Ship the site".to_owned()),
        archived: false,
        pinned: None,
        project: Some(project()),
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
        place: 0,
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: own,
    }
}

/// What the fake daemon answers with, and keeps.
struct Stored {
    /// The Bridge's state, as the defaults' report has it.
    state: Value,
    /// The Project's links.
    links: Value,
    /// How many times Ensemblr's Projects were listed: from the second,
    /// Docs is among them, as a Project added in Ensemblr since.
    listed: usize,
}

/// A daemon whose Ensemblr is in `state`, listing Website and API, and
/// whose Project links Website. It keeps the links it is given, unless
/// one is called "refuse".
fn daemon(state: Value) -> FakeDaemon {
    let stored = Arc::new(Mutex::new(Stored {
        state,
        links: json!([{"id": "web", "name": "Website"}]),
        listed: 0,
    }));
    FakeDaemon::start(move |request| {
        let mut stored = stored.lock().unwrap_or_else(PoisonError::into_inner);
        match request["type"].as_str() {
            Some("connectors") => json!({"ok": {"type": "connectors", "report": {
                "connectors": [],
                "named": [],
                "ensemblr": {"state": stored.state},
            }}}),
            Some("list_projects") => json!({"ok": {"type": "projects", "projects": [{
                "id": PROJECT,
                "name": "Launch",
                "folders": [],
                "read_only": [],
                "account": "this-machine",
                "places": [],
                "conflicts": [],
                "ensemblr_projects": stored.links,
            }]}}),
            Some("list_ensemblr_projects") => {
                stored.listed += 1;
                let mut projects = vec![
                    json!({"id": "web", "name": "Website"}),
                    json!({"id": "api", "name": "API"}),
                ];
                if stored.listed > 1 {
                    projects.push(json!({"id": "docs", "name": "Docs"}));
                }
                json!({"ok": {"type": "ensemblr_projects", "projects": projects}})
            }
            Some("set_ensemblr_projects")
                if request["projects"]
                    .as_array()
                    .is_some_and(|all| all.iter().any(|p| p["name"] == "refuse")) =>
            {
                refused("invalid_request", "that name is refused")
            }
            Some("set_ensemblr_projects") => {
                if request["owner"]["type"] == "project" {
                    stored.links = request["projects"].clone();
                }
                done()
            }
            _ => refused("unsupported", "not in this test"),
        }
    })
}

fn running() -> Value {
    json!({"kind": "running"})
}

/// The app connected to `fake` with the Task listed, once it has read the
/// Projects, and the model for `owner`, once the defaults' report says how
/// Ensemblr is.
fn connected(
    fake: &FakeDaemon,
    owner: Owner,
    task_links: Vec<EnsemblrProjectInfo>,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<EnsemblrLinksModel>, Runtime) {
    let runtime = runtime::start().unwrap();
    let client = fake.client(&runtime, cx);
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    app.update(cx, |app, cx| {
        let tasks = vec![task(task_links)];
        app.receive(ListFeed::Connected { client, tasks }, cx);
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.projects().get(project()).is_some())
    });
    let model = cx.new(|cx| EnsemblrLinksModel::new(app.clone(), owner, cx));
    wait_until(cx, |cx| {
        model.read_with(cx, |model, cx| model.bridge().read(cx).shown().is_some())
    });
    (app, model, runtime)
}

fn rows(model: &Entity<EnsemblrLinksModel>, cx: &TestAppContext) -> Vec<LinkRow> {
    model.read_with(cx, EnsemblrLinksModel::rows)
}

fn row(id: &str, name: &str, checked: bool, inherited: bool) -> LinkRow {
    LinkRow {
        project: info(id, name),
        inherited,
        own: checked && !inherited,
        missing: false,
    }
}

fn listed(model: &Entity<EnsemblrLinksModel>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| matches!(model.listing(), Listing::Read))
    });
}

#[gpui::test]
fn while_ensemblr_runs_its_projects_show_beside_the_links(cx: &mut TestAppContext) {
    let fake = daemon(running());
    let (_app, model, _runtime) = connected(&fake, Owner::Project(project()), Vec::new(), cx);
    listed(&model, cx);

    assert_eq!(
        rows(&model, cx),
        [
            row("web", "Website", true, false),
            row("api", "API", false, false)
        ]
    );
    model.read_with(cx, |model, cx| {
        assert!(!model.is_hidden(cx));
        assert_eq!(model.unavailable(cx), None);
    });
}

#[gpui::test]
fn checking_a_project_shows_at_once_and_sends_the_whole_list(cx: &mut TestAppContext) {
    let fake = daemon(running());
    let (app, model, _runtime) = connected(&fake, Owner::Project(project()), Vec::new(), cx);
    listed(&model, cx);

    model.update(cx, |model, cx| model.toggle(&info("api", "API"), true, cx));
    // It shows at once.
    assert!(rows(&model, cx)[1].checked());
    wait_until(cx, |_| fake.requests("set_ensemblr_projects").len() == 1);
    assert_eq!(
        fake.requests("set_ensemblr_projects"),
        vec![json!({
            "type": "set_ensemblr_projects",
            "owner": {"type": "project", "id": PROJECT},
            "projects": [{"id": "web", "name": "Website"}, {"id": "api", "name": "API"}],
        })]
    );

    // The daemon says the Projects changed; the list it reads holds both.
    app.update(cx, |app, cx| {
        app.receive(ListFeed::Event(TaskListEvent::ProjectsChanged), cx);
    });
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.projects()
                .get(project())
                .is_some_and(|info| info.ensemblr_projects.len() == 2)
        })
    });
    assert_eq!(
        rows(&model, cx),
        [
            row("web", "Website", true, false),
            row("api", "API", true, false)
        ]
    );
    model.read_with(cx, |model, _| assert_eq!(model.refusal(), None));
}

#[gpui::test]
fn a_refused_change_goes_back_and_says_why(cx: &mut TestAppContext) {
    let fake = daemon(running());
    let (_app, model, _runtime) = connected(&fake, Owner::Project(project()), Vec::new(), cx);
    listed(&model, cx);

    model.update(cx, |model, cx| {
        model.toggle(&info("bad", "refuse"), true, cx);
    });
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.refusal().is_some())
    });

    model.read_with(cx, |model, _| {
        assert!(model.refusal().unwrap().starts_with(REFUSED.get()));
    });
    assert_eq!(
        rows(&model, cx),
        [
            row("web", "Website", true, false),
            row("api", "API", false, false)
        ]
    );
}

#[gpui::test]
fn while_ensemblr_isnt_running_only_the_links_show_with_why(cx: &mut TestAppContext) {
    let fake = daemon(json!({"kind": "not_running"}));
    let (_app, model, _runtime) = connected(&fake, Owner::Project(project()), Vec::new(), cx);

    assert_eq!(rows(&model, cx), [row("web", "Website", true, false)]);
    model.read_with(cx, |model, cx| {
        assert!(!model.is_hidden(cx));
        assert!(
            model
                .unavailable(cx)
                .unwrap()
                .starts_with("Ensemblr isn't running.")
        );
    });
    // Nothing asks Ensemblr for its Projects.
    assert_eq!(fake.requests("list_ensemblr_projects"), Vec::<Value>::new());

    // An unlinked one still goes.
    model.update(cx, |model, cx| {
        model.toggle(&info("web", "Website"), false, cx);
    });
    wait_until(cx, |_| fake.requests("set_ensemblr_projects").len() == 1);
    assert_eq!(
        fake.requests("set_ensemblr_projects")[0]["projects"],
        json!([])
    );
}

#[gpui::test]
fn nothing_shows_while_ensemblr_isnt_installed(cx: &mut TestAppContext) {
    let fake = daemon(json!({"kind": "not_installed"}));
    let (_app, model, _runtime) = connected(&fake, Owner::Project(project()), Vec::new(), cx);

    model.read_with(cx, |model, cx| assert!(model.is_hidden(cx)));
}

#[gpui::test]
fn a_task_shows_its_projects_links_locked_and_sends_only_its_own(cx: &mut TestAppContext) {
    let fake = daemon(running());
    let (_app, model, _runtime) = connected(&fake, Owner::Task(task_id()), Vec::new(), cx);
    listed(&model, cx);

    assert_eq!(
        rows(&model, cx),
        [
            row("web", "Website", true, true),
            row("api", "API", false, false)
        ]
    );

    model.update(cx, |model, cx| model.toggle(&info("api", "API"), true, cx));
    wait_until(cx, |_| fake.requests("set_ensemblr_projects").len() == 1);
    assert_eq!(
        fake.requests("set_ensemblr_projects"),
        vec![json!({
            "type": "set_ensemblr_projects",
            "owner": {"type": "task", "id": TASK},
            "projects": [{"id": "api", "name": "API"}],
        })]
    );
}

#[gpui::test]
fn unlink_refusal_restores_both_sources(cx: &mut TestAppContext) {
    let fake = daemon(running());
    let own = vec![info("web", "Website"), info("bad", "refuse")];
    let (_app, model, _runtime) = connected(&fake, Owner::Task(task_id()), own, cx);
    listed(&model, cx);
    let dual = |rows: &[LinkRow]| rows[0].inherited && rows[0].own;
    assert!(dual(&rows(&model, cx)));

    model.update(cx, |model, cx| {
        model.toggle(&info("web", "Website"), false, cx);
    });
    let pending = rows(&model, cx);
    assert!(pending[0].inherited && !pending[0].own);
    wait_until(cx, |cx| {
        model.read_with(cx, |model, _| model.refusal().is_some())
    });

    assert!(dual(&rows(&model, cx)));
}

#[gpui::test]
fn the_remove_button_of_a_chip_linked_twice_leaves_the_projects_link(cx: &mut TestAppContext) {
    let fake = daemon(running());
    let own = vec![info("web", "Website")];
    let (_app, model, _runtime) = connected(&fake, Owner::Task(task_id()), own, cx);
    listed(&model, cx);
    cx.update(gpui_component::init);
    let shown = model.clone();
    let (_, window) = cx.add_window_view(|window, cx| {
        let field = cx.new(|cx| LinkField::new(shown, window, cx));
        gpui::base::Root::new(field, window, cx)
    });
    window.run_until_parked();
    let remove = window
        .debug_bounds("ensemblr-link-0190f0e2-6c1e-7b1a-9f00-0000000000cc-chip-web-remove")
        .unwrap();

    window.simulate_click(remove.center(), Modifiers::none());

    wait_until(window, |_| {
        fake.requests("set_ensemblr_projects").len() == 1
    });
    assert_eq!(
        fake.requests("set_ensemblr_projects")[0]["projects"],
        json!([])
    );
    let left = model.read_with(window, EnsemblrLinksModel::rows);
    assert!(left[0].inherited && !left[0].own, "{left:?}");
    window.run_until_parked();
    assert!(
        window
            .debug_bounds("ensemblr-link-0190f0e2-6c1e-7b1a-9f00-0000000000cc-chip-web-remove")
            .is_none()
    );
}

#[gpui::test]
fn a_task_whose_project_links_none_has_no_links_until_it_links_one(cx: &mut TestAppContext) {
    let fake = daemon(running());
    let (app, model, _runtime) = connected(&fake, Owner::Task(task_id()), Vec::new(), cx);
    app.update(cx, |app, cx| {
        let mut projects: Vec<_> = app.projects().iter().cloned().collect();
        projects[0].ensemblr_projects.clear();
        app.projects_loaded(projects, cx);
    });
    model.read_with(cx, |model, cx| {
        assert_eq!(model.inherited(cx), []);
        assert_eq!(model.own(cx), []);
    });

    app.update(cx, |app, cx| {
        let linked = task(vec![info("api", "API")]);
        app.receive(ListFeed::Event(TaskListEvent::Changed(linked)), cx);
    });
    model.read_with(cx, |model, cx| {
        assert_eq!(model.own(cx), [info("api", "API")]);
    });
}

#[gpui::test]
fn a_project_added_in_ensemblr_shows_after_the_list_is_read_again(cx: &mut TestAppContext) {
    let fake = daemon(running());
    let (_app, model, _runtime) = connected(&fake, Owner::Project(project()), Vec::new(), cx);
    listed(&model, cx);
    assert_eq!(rows(&model, cx).len(), 2);

    model.update(cx, EnsemblrLinksModel::refresh_listed);
    assert_eq!(rows(&model, cx).len(), 2);
    assert!(model.read_with(cx, |model, _| model.is_reading()));
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_reading()));

    assert_eq!(rows(&model, cx).len(), 3);
    assert_eq!(rows(&model, cx)[2], row("docs", "Docs", false, false));
}

#[gpui::test]
fn asking_to_read_again_while_a_read_runs_sends_one_request(cx: &mut TestAppContext) {
    let fake = daemon(running());
    let (_app, model, _runtime) = connected(&fake, Owner::Project(project()), Vec::new(), cx);
    listed(&model, cx);

    model.update(cx, EnsemblrLinksModel::refresh_listed);
    model.update(cx, EnsemblrLinksModel::refresh_listed);
    model.update(cx, EnsemblrLinksModel::read_listed);
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_reading()));

    assert_eq!(fake.requests("list_ensemblr_projects").len(), 2);
}

#[gpui::test]
fn reading_again_while_ensemblr_isnt_running_asks_nothing(cx: &mut TestAppContext) {
    let fake = daemon(json!({"kind": "not_running"}));
    let (_app, model, _runtime) = connected(&fake, Owner::Project(project()), Vec::new(), cx);

    model.update(cx, EnsemblrLinksModel::refresh_listed);

    assert_eq!(fake.requests("list_ensemblr_projects").len(), 0);
}

/// A daemon whose Ensemblr runs and whose list of Ensemblr's Projects is
/// held until the returned channel is sent on; whether that request arrived.
fn daemon_holding_the_list() -> (FakeDaemon, std::sync::mpsc::Sender<()>, Arc<AtomicBool>) {
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = Mutex::new(held);
    let arrived = Arc::new(AtomicBool::new(false));
    let arrival = Arc::clone(&arrived);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("connectors") => json!({"ok": {"type": "connectors", "report": {
            "connectors": [],
            "named": [],
            "ensemblr": {"state": running()},
        }}}),
        Some("list_projects") => json!({"ok": {"type": "projects", "projects": [{
            "id": PROJECT,
            "name": "Launch",
            "folders": [],
            "read_only": [],
            "account": "this-machine",
            "places": [],
            "conflicts": [],
            "ensemblr_projects": [],
        }]}}),
        Some("list_ensemblr_projects") => {
            arrival.store(true, Ordering::SeqCst);
            let _waited = held
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv_timeout(crate::state::fake_daemon::PATIENCE);
            json!({"ok": {"type": "ensemblr_projects", "projects": []}})
        }
        _ => refused("unsupported", "not in this test"),
    });
    (fake, release, arrived)
}

#[gpui::test]
fn a_first_read_that_is_abandoned_offers_try_again_instead_of_nothing(cx: &mut TestAppContext) {
    let (fake, release, arrived) = daemon_holding_the_list();
    let (_app, model, runtime) = connected(&fake, Owner::Project(project()), Vec::new(), cx);
    wait_until(cx, |_| arrived.load(Ordering::SeqCst));
    assert_eq!(
        model.read_with(cx, |model, _| model.listing().clone()),
        Listing::Reading
    );

    drop(runtime);
    wait_until(cx, |cx| model.read_with(cx, |model, _| !model.is_reading()));

    assert!(
        model.read_with(cx, |model, _| matches!(model.listing(), Listing::Failed(_))),
        "a retry is on screen"
    );
    let _released = release.send(());
}
