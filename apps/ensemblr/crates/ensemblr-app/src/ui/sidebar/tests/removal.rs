//! Removing a repository from every computer the app is connected to
//! (ADR 0286), on two daemons of their own.

use ensemblr_client::{Client, ProjectInfo, WorkspacesEvent};
use ensemblr_core::{EnvironmentId, Lifecycle, ProjectId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::model::Connection;
use crate::model::workspaces::testing::{project, project_id, workspace};
use crate::state::app::{AppState, Feed};
use crate::state::environments::Slot;
use crate::state::fake_daemon::{FakeDaemon, done, gate, wait_until_window as wait_until};
use crate::ui::sidebar::dialogs::delete_project;

/// The app connected to two daemons, both cloning one repository.
struct Fleet {
    /// This computer's daemon.
    here: FakeDaemon,
    /// Studio's.
    there: FakeDaemon,
    /// The app.
    app: Entity<AppState>,
    /// The app's own connection to Studio.
    studio: Client,
    /// What its clients run on.
    runtime: Runtime,
}

/// The Environment numbered `n`; 1 is this computer, 2 is Studio.
fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

/// A daemon that answers a removal with `removal` and anything else as done.
///
/// # Arguments
///
/// * `removal` - the outcome of `remove_project`.
///
/// # Returns
///
/// The daemon.
fn daemon(removal: Value) -> FakeDaemon {
    FakeDaemon::start(move |request| {
        if request.to_string().contains("remove_project") {
            removal.clone()
        } else {
            done()
        }
    })
}

/// Workspace `n` of Project `of`, archived.
///
/// # Arguments
///
/// * `n` - the Workspace's number.
/// * `of` - its Project's.
///
/// # Returns
///
/// The event that says so.
fn archived(n: u128, of: u128) -> WorkspacesEvent {
    let mut summary = workspace(n, of, "kept");
    summary.lifecycle = Lifecycle::Archived;
    WorkspacesEvent::WorkspaceChanged(summary)
}

/// A third clone of the repository the two computers share.
fn third_clone() -> ProjectInfo {
    let mut info = project(2, "r-again");
    info.origin = Some("github.com/o/r".to_owned());
    info
}

/// The app on [`AppState::two_environments`] through `here` and `there`, after
/// `change`.
///
/// # Arguments
///
/// * `here` - this computer's daemon.
/// * `there` - Studio's.
/// * `change` - what the test adds to the state.
/// * `cx` - the test's context.
///
/// # Returns
///
/// The two daemons, the app and its runtime.
fn fleet(
    here: FakeDaemon,
    there: FakeDaemon,
    change: impl FnOnce(AppState) -> AppState,
    cx: &mut TestAppContext,
) -> (Fleet, &mut VisualTestContext) {
    let runtime = crate::runtime::start().expect("the runtime starts");
    let [mine, theirs] = [&here, &there].map(|fake| {
        runtime
            .block_on(Client::connect(fake.socket(), "removal tests"))
            .expect("the fake answers")
    });
    FakeDaemon::allow(cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let state = AppState::two_environments()
        .with_io(&io)
        .with_environment_client(env(1), mine)
        .with_environment_client(env(2), theirs.clone());
    let state = change(state);
    let app = cx.new(|_| state);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let fleet = Fleet {
        here,
        there,
        app,
        studio: theirs,
        runtime,
    };
    (fleet, window)
}

/// The ids `fake` was asked to remove, sorted.
///
/// # Arguments
///
/// * `fake` - the daemon.
///
/// # Returns
///
/// The ids, as the requests wrote them.
fn asked(fake: &FakeDaemon) -> Vec<String> {
    let mut ids: Vec<String> = fake
        .requests("remove_project")
        .iter()
        .map(ToString::to_string)
        .collect();
    ids.sort();
    ids
}

/// Whether each of `requests` names the Project in `ids` at its place.
///
/// # Arguments
///
/// * `requests` - what a daemon was asked, sorted.
/// * `ids` - the Projects expected, in order.
///
/// # Returns
///
/// `true` when there are as many and each holds its id.
fn name_only(requests: &[String], ids: &[ProjectId]) -> bool {
    requests.len() == ids.len()
        && requests
            .iter()
            .zip(ids)
            .all(|(request, id)| request.contains(&id.to_string()))
}

/// Opens the removal's dialog over the repository of Project 1.
///
/// # Arguments
///
/// * `fleet` - the app.
/// * `window` - its window.
fn ask(fleet: &Fleet, window: &mut VisualTestContext) {
    let app = fleet.app.clone();
    window.update(|window, cx| delete_project(app, project_id(1), window, cx));
    window.run_until_parked();
}

/// Archives the one live Workspace of each clone.
fn all_archived(mut state: AppState) -> AppState {
    state.fold(Feed::Event(archived(1, 1)));
    state.fold_into(Slot::Other(0), Feed::Event(archived(101, 101)));
    state
}

#[gpui::test]
fn a_live_workspace_on_another_computer_blocks_the_removal_and_names_it(cx: &mut TestAppContext) {
    let mine_archived = |mut state: AppState| {
        state.fold(Feed::Event(archived(1, 1)));
        state
    };
    let (fleet, window) = fleet(daemon(done()), daemon(done()), mine_archived, cx);
    let removal = fleet
        .app
        .read_with(window, |app, _| app.removal(project_id(1)))
        .unwrap();
    assert_eq!((removal.live, removal.archived), (1, 1));
    assert_eq!(removal.live_on, ["Studio"]);

    ask(&fleet, window);
    window.simulate_keystrokes("enter");
    window.run_until_parked();

    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    assert_eq!(asked(&fleet.here), Vec::<String>::new());
    assert_eq!(asked(&fleet.there), Vec::<String>::new());
}

#[gpui::test]
fn the_dialog_names_a_computer_that_cant_be_reached(cx: &mut TestAppContext) {
    let with_laptop = |state: AppState| {
        state.with_environment_down(env(3), "Laptop", Connection::Unreachable, None, Vec::new())
    };
    let (fleet, window) = fleet(daemon(done()), daemon(done()), with_laptop, cx);

    let removal = fleet
        .app
        .read_with(window, |app, _| app.removal(project_id(1)))
        .unwrap();

    assert_eq!(removal.unreachable, ["Laptop"]);
}

#[gpui::test]
fn one_confirm_sends_each_clone_to_its_own_computer(cx: &mut TestAppContext) {
    let gone = json!({"err": {"code": "unknown_project", "project": project_id(101)}});
    let (fleet, window) = fleet(daemon(done()), daemon(gone), all_archived, cx);

    ask(&fleet, window);
    crate::ui::chat::view::tests::press_danger(window);
    wait_until(window, |_| {
        !asked(&fleet.here).is_empty() && !asked(&fleet.there).is_empty()
    });

    assert!(name_only(&asked(&fleet.here), &[project_id(1)]));
    assert!(name_only(&asked(&fleet.there), &[project_id(101)]));
}

#[gpui::test]
fn two_clones_on_one_computer_are_both_removed(cx: &mut TestAppContext) {
    let cloned_twice = |mut state: AppState| {
        state.fold(Feed::Event(WorkspacesEvent::ProjectChanged(third_clone())));
        all_archived(state)
    };
    let (fleet, window) = fleet(daemon(done()), daemon(done()), cloned_twice, cx);

    ask(&fleet, window);
    crate::ui::chat::view::tests::press_danger(window);
    wait_until(window, |_| asked(&fleet.here).len() == 2);

    assert!(name_only(
        &asked(&fleet.here),
        &[project_id(1), project_id(2)]
    ));
}

#[gpui::test]
fn this_computers_own_daemon_being_away_is_said_too(cx: &mut TestAppContext) {
    let own_away = |mut state: AppState| {
        state.fold(Feed::Event(WorkspacesEvent::Disconnected));
        state
    };
    let (fleet, window) = fleet(daemon(done()), daemon(done()), own_away, cx);

    let removal = fleet
        .app
        .read_with(window, |app, _| app.removal(project_id(101)))
        .unwrap();

    assert_eq!(
        removal.unreachable,
        [crate::strings::environments::THIS_MACHINE.get()]
    );
}

#[gpui::test]
fn a_computer_that_connects_under_the_dialog_is_not_asked(cx: &mut TestAppContext) {
    let studio_away = |mut state: AppState| {
        state.fold(Feed::Event(archived(1, 1)));
        state.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
        state
    };
    let (fleet, window) = fleet(daemon(done()), daemon(done()), studio_away, cx);
    ask(&fleet, window);
    let mut theirs = project(101, "r");
    theirs.origin = Some("github.com/o/r".to_owned());
    fleet.app.update(window, |app, _| {
        app.fold_into(
            Slot::Other(0),
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![theirs],
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
        );
    });

    crate::ui::chat::view::tests::press_danger(window);
    wait_until(window, |_| !asked(&fleet.here).is_empty());
    let marker = project_id(9);
    let studio = fleet.studio.clone();
    fleet
        .runtime
        .block_on(async move { studio.remove_project(marker).await })
        .expect("Studio answers");

    assert!(name_only(&asked(&fleet.there), &[marker]));
}

#[gpui::test]
fn a_refusal_is_said_while_another_computer_has_not_answered(cx: &mut TestAppContext) {
    let (release, hold) = gate();
    let silent = FakeDaemon::start(move |request| {
        if request.to_string().contains("remove_project") {
            hold();
        }
        done()
    });
    let refusal = json!({"err": {"code": "project_has_workspaces", "count": 1}});
    let (fleet, window) = fleet(silent, daemon(refusal), all_archived, cx);

    ask(&fleet, window);
    crate::ui::chat::view::tests::press_danger(window);
    wait_until(window, |cx| {
        cx.update(|window, cx| window.notifications(cx).len() == 1)
    });

    assert!(name_only(&asked(&fleet.there), &[project_id(101)]));
    drop(release);
}
