//! The sidebar scenes (phase 7, Builder B): the footer's health popover
//! and a Workspace row's menu, from the command table (plan §4.1 #6, #7);
//! a Project header's menu and its Create from… on pull requests, on
//! branches and on a Backlog long enough to scroll, its search focused.

use ensemblr_client::across::AcrossError;
use ensemblr_client::integrations::TrackersEvent;
use ensemblr_client::{
    BranchInfo, ClientError, Failure, ForgeInfo, GitCommand, PullRequestInfo, WorkspacesEvent,
};
use ensemblr_core::forge::{Forge, ForgeCapabilities};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window, point, px};

use super::fixtures::{crowded, pickups};
use super::surfaces::surface;
use super::{Chromes, Scene};
use crate::model::create_from::Tab;
use crate::model::workspaces::testing::{project_id, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::sidebar::OpenPopover;
use ensemblr_core::review::CommitId;

/// Every sidebar scene. `create-from-issues-refreshing` is the dialog as it
/// opens, the cached issues showing while Refresh turns.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("sidebar-scrollbar", scrollbar),
        scene("sidebar-pickup", picked),
        scene("health-popover", health_popover),
        scene("row-menu", row_menu),
        scene("project-menu", project_menu),
        scene("create-from-pulls", |chrome, window, cx| {
            create_from(Tab::PullRequests, 1, false, chrome, window, cx)
        }),
        scene("create-from-gitlab-merge-requests", |chrome, window, cx| {
            create_from_on(
                Some(Forge::Gitlab),
                Tab::PullRequests,
                1,
                chrome,
                window,
                cx,
            )
        }),
        scene("create-from-gitlab-merge-requests-empty", gitlab_empty),
        scene("create-from-branches", |chrome, window, cx| {
            create_from(Tab::Branches, 2, false, chrome, window, cx)
        }),
        scene("create-from-issues", |chrome, window, cx| {
            create_from(Tab::Issues, 0, false, chrome, window, cx)
        }),
        scene("create-from-issues-refreshing", |chrome, window, cx| {
            create_from(Tab::Issues, 0, true, chrome, window, cx)
        }),
        scene("create-from-issues-elsewhere", |chrome, window, cx| {
            elsewhere(Backlog::Linear, chrome, window, cx)
        }),
        scene("create-from-issues-mixed", mixed),
        scene("create-from-issues-unavailable", |chrome, window, cx| {
            elsewhere(Backlog::Away, chrome, window, cx)
        }),
        scene("create-from-issues-failed", |chrome, window, cx| {
            elsewhere(Backlog::Failed, chrome, window, cx)
        }),
        scene("create-from-issues-empty", |chrome, window, cx| {
            elsewhere(Backlog::Empty, chrome, window, cx)
        }),
        scene("new-workspace-issues-machines", machines_picker),
        scene("new-workspace-issues-cloning", picker_cloning),
        scene("create-from-cloning", |chrome, window, cx| {
            bare_machine(false, chrome, window, cx)
        }),
        scene("create-from-clone-failed", |chrome, window, cx| {
            bare_machine(true, chrome, window, cx)
        }),
        scene("new-workspace-issues-clone-failed", picker_clone_failed),
        scene("create-from-creating", |chrome, window, cx| {
            made(None, chrome, window, cx)
        }),
        scene("create-from-failed", |chrome, window, cx| {
            let why = "you/project-menu is checked out in another worktree.";
            made(Some(why), chrome, window, cx)
        }),
        scene("create-from-fork", |chrome, window, cx| {
            create_from(Tab::PullRequests, 3, false, chrome, window, cx)
        }),
        scene("create-from-fork-question", fork_question),
    ]
}

/// The sidebar with some of its Workspaces started by pickups.
fn picked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| pickups());
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.open.sidebar = true, cx);
    });
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
        .into()
}

/// Returns the scenes that open one of the Issues toolbar's menus, with what
/// a person does to open each.
pub(super) fn menu_surfaces() -> Vec<super::surface::Surface> {
    let open = |name, probe| {
        surface(
            name,
            |chrome, window, cx| elsewhere(Backlog::Mixed, chrome, window, cx),
            probe,
        )
    };
    let machines = |name, build| surface(name, build, |driver| driver.click("create-from-machine"));
    vec![
        machines("create-from-machines", |chrome, window, cx| {
            machine_menu(1, chrome, window, cx)
        }),
        machines("create-from-no-remote", |chrome, window, cx| {
            machine_menu(2, chrome, window, cx)
        }),
        open("create-from-issues-organizations", |driver| {
            driver.click("create-from-organization");
        }),
        open("create-from-issues-projects", |driver| {
            driver.click("create-from-project-filter");
        }),
    ]
}

/// What Studio's Backlog holds in an "elsewhere" scene.
#[derive(Clone, Copy)]
enum Backlog {
    /// One Linear organization's issues.
    Linear,
    /// Linear's and Kaneo's, of several organizations and projects.
    Mixed,
    /// Nothing: Studio isn't connected.
    Away,
    /// Nothing: Studio's issues couldn't be followed.
    Failed,
    /// Nothing: no issue is waiting to start.
    Empty,
}

/// The crowded app with Studio beside this Machine: Studio clones the first
/// Project too, as Project 101, and its Backlog holds what `backlog` says.
fn with_studio(backlog: Backlog) -> AppState {
    use crate::state::environments::Slot;
    use crate::ui::create_from::testing::{long_backlog, mixed_backlog};

    let env = |n| ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(n));
    let mut state = crowded();
    let Some(mut first) = state.store().project(project_id(1)).cloned() else {
        return state;
    };
    first.origin = Some("github.com/you/ensemblr".to_owned());
    first.origin_url = Some("git@github.com:you/ensemblr.git".to_owned());
    state.fold(Feed::Event(WorkspacesEvent::ProjectChanged(first.clone())));
    let mut clone = first;
    clone.id = project_id(101);
    let remote = crate::model::workspaces::Everything {
        projects: vec![clone],
        ..crate::model::workspaces::Everything::default()
    };
    let mut state =
        state
            .with_own_environment(env(1))
            .with_ready_environment(env(2), "Studio", remote);
    match backlog {
        Backlog::Linear => {
            let issues = long_backlog()
                .into_iter()
                .map(|issue| ensemblr_core::integrations::TrackerIssue {
                    takers: vec![project_id(101)],
                    ..issue
                })
                .collect();
            state.with_backlog_in(env(2), issues)
        }
        Backlog::Mixed => state.with_backlog_in(env(2), mixed_backlog(project_id(101), (7, 8))),
        Backlog::Away => {
            state.fold_into(Slot::Other(0), Feed::Event(WorkspacesEvent::Disconnected));
            state
        }
        Backlog::Failed => {
            let mut state = state.with_backlog_in(env(2), Vec::new());
            state
                .trackers
                .fold_elsewhere(env(2), crate::state::trackers::Fed::Failed);
            state
        }
        Backlog::Empty => state.with_backlog_in(env(2), Vec::new()),
    }
}

/// The long name of the Machine with no clone.
const BARE: &str = "Mac Studio in the upstairs recording room";

/// The Environment numbered `n` of [`fleet`].
fn environment(n: u128) -> ensemblr_core::EnvironmentId {
    ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

/// [`with_studio`] with a Machine that has no clone, under a long name, one
/// that can't be reached and one that needs an update.
fn fleet() -> AppState {
    use crate::model::Connection;

    with_studio(Backlog::Empty)
        .with_ready_environment(
            environment(3),
            BARE,
            crate::model::workspaces::Everything::default(),
        )
        .with_environment_down(
            environment(4),
            "Living room Mac mini",
            Connection::Unreachable,
            None,
            Vec::new(),
        )
        .with_environment_down(
            environment(5),
            "Tower",
            Connection::Incompatible,
            None,
            Vec::new(),
        )
}

/// Create from… on Project `n`'s branches over the [`fleet`], for its
/// Machine menu: the first Project has a remote, the second none.
fn machine_menu(n: u128, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| fleet());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    let held = held_branch(&app, cx);
    window.defer(cx, move |window, cx| {
        let dialog = crate::ui::create_from::open(&app, project_id(n), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Branches, sources(&held, None), 1, window, cx);
        });
    });
    main.into()
}

/// Why the clone to the Machine with no clone failed, as the app says when
/// git can't reach the repository.
fn clone_failure(app: &Entity<AppState>, cx: &App) -> String {
    let error = AcrossError::Client(ClientError::Daemon(Failure::GitFailed {
        command: GitCommand::Fetch,
        status: Some(128),
    }));
    app.read(cx).clone_failed(environment(3), &error)
}

/// Create from… on the first Project's branches for the Machine with no
/// clone: the chosen row waiting for it, or, with `failed`, why the clone
/// failed.
fn bare_machine(failed: bool, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| fleet());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    let held = held_branch(&app, cx);
    window.defer(cx, move |window, cx| {
        let dialog = crate::ui::create_from::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Branches, sources(&held, None), 1, window, cx);
            let why = failed.then(|| clone_failure(&app, cx));
            dialog.show_clone(environment(3), why.as_deref(), cx);
        });
    });
    main.into()
}

/// The Issues view's picker waiting for the clone to the Machine that has
/// none.
fn picker_cloning(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let issues = crate::ui::create_from::testing::mixed_backlog(project_id(1), (1, 2));
    let app = cx.new(|_| fleet().with_backlog_in(environment(1), issues));
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        crate::ui::integrations::trackers::choose_cloning(&app, environment(3), window, cx);
    });
    main.into()
}

/// The Issues view's picker after the clone to the Machine that has none
/// failed.
fn picker_clone_failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let issues = crate::ui::create_from::testing::mixed_backlog(project_id(1), (1, 2));
    let app = cx.new(|_| fleet().with_backlog_in(environment(1), issues));
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        let why = clone_failure(&app, cx);
        crate::ui::integrations::trackers::choose_failed(&app, environment(3), why, window, cx);
    });
    main.into()
}

/// The Issues view's picker with two Machines, which says beside the
/// repository which of them the Workspace lands on.
fn machines_picker(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let env = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
    let issues = crate::ui::create_from::testing::mixed_backlog(project_id(1), (1, 2));
    let app = cx.new(|_| with_studio(Backlog::Empty).with_backlog_in(env, issues));
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        crate::ui::integrations::trackers::choose(&app, None, window, cx);
    });
    main.into()
}

/// Create from… on Studio's clone of the first Project, on Issues, over
/// what Studio's Backlog holds.
fn elsewhere(backlog: Backlog, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| with_studio(backlog));
    if matches!(backlog, Backlog::Empty) {
        app.update(cx, |app, cx| {
            app.set_issues_fixture(crate::ui::create_from::testing::two_organizations(), cx);
        });
    }
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        let dialog = crate::ui::create_from::open(&app, project_id(101), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Issues, (Vec::new(), Vec::new()), 0, window, cx);
        });
    });
    main.into()
}

/// Create from… on this Machine's clone, on Issues, over a Backlog of
/// Linear's and Kaneo's issues from several organizations.
fn mixed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    app.update(cx, |app, _| {
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            TrackersEvent::Resubscribed {
                issues: crate::ui::create_from::testing::mixed_backlog(project_id(1), (1, 2)),
                freshness: Vec::new(),
            },
        );
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        let dialog = crate::ui::create_from::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Issues, (Vec::new(), Vec::new()), 0, window, cx);
        });
    });
    main.into()
}

/// Bars kept shown, as while the list scrolls: the Projects list's bar at
/// the sidebar's right edge, over the list.
fn scrollbar(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    ensemblr_ui::scrollbars::auto_hide(false, cx);
    main_window(chrome, window, cx).into()
}

/// The footer's popover open: the daemon ready, Claude Code ready, Codex
/// not signed in, Pi not installed.
fn health_popover(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    health_open(main_window(chrome, window, cx), cx)
}

/// Returns `main`, a fixture's Main window, with the health popover opened
/// through `cx`.
pub(super) fn health_open(main: Entity<MainWindow>, cx: &mut App) -> AnyView {
    let sidebar = main.read(cx).sidebar().clone();
    sidebar.update(cx, |sidebar, cx| {
        sidebar.set_popover_open(OpenPopover::Health, true, cx);
    });
    main.into()
}

/// The crowded sidebar with one row's menu open beside it.
fn row_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let main = main_window(chrome, window, cx);
    let sidebar = main.read(cx).sidebar().clone();
    sidebar.update(cx, |sidebar, cx| {
        sidebar.open_menu(workspace_id(4), point(px(188.), px(426.)), window, cx);
    });
    main.into()
}

/// The crowded sidebar with the first Project's header menu open.
fn project_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    // Its items show their chords, as the app binds them at start.
    crate::command::keys::bind(cx);
    let main = main_window(chrome, window, cx);
    let sidebar = main.read(cx).sidebar().clone();
    sidebar.update(cx, |sidebar, cx| {
        // Right-clicked on the header itself (y 309), as a person would; at
        // y 150 it opened over Needs you and read as a menu flipped upward.
        sidebar.open_project_menu(project_id(1), point(px(160.), px(312.)), window, cx);
    });
    main.into()
}

/// Create from… on the first Project, on `tab` with row `selected`: its
/// first Workspace holds one branch and one pull request's head. With
/// `refreshing`, the Backlog is being read again.
fn create_from(
    tab: Tab,
    selected: usize,
    refreshing: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    create_from_with(None, tab, selected, refreshing, chrome, window, cx)
}

/// [`create_from`] with the first Project on `forge`, its pull or merge
/// requests listed as that forge names them.
fn create_from_on(
    forge: Option<Forge>,
    tab: Tab,
    selected: usize,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    create_from_with(forge, tab, selected, false, chrome, window, cx)
}

/// Create from… on the first Project, on a GitLab Project whose merge
/// request list is empty.
fn gitlab_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    app.update(cx, |app, _| on_forge(app, Forge::Gitlab));
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        let dialog = crate::ui::create_from::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::PullRequests, (Vec::new(), Vec::new()), 0, window, cx);
        });
    });
    main.into()
}

/// The first Project on `forge`, as the daemon would decide it.
fn on_forge(app: &mut AppState, forge: Forge) {
    let Some(mut project) = app.store().project(project_id(1)).cloned() else {
        return;
    };
    let (host, path) = match forge {
        Forge::Github => ("github.com", "you/ensemblr"),
        Forge::Gitlab => ("gitlab.com", "you/ensemblr"),
    };
    project.forge = Some(ForgeInfo {
        forge,
        host: host.to_owned(),
        path: path.to_owned(),
        web_url: format!("https://{host}/{path}"),
        capabilities: ForgeCapabilities::default(),
    });
    app.fold(Feed::Event(WorkspacesEvent::ProjectChanged(project)));
}

/// The shared body of the Create from… scenes: the first Project on
/// `forge` when given.
fn create_from_with(
    forge: Option<Forge>,
    tab: Tab,
    selected: usize,
    refreshing: bool,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| crowded());
    if let Some(forge) = forge {
        app.update(cx, |app, _| on_forge(app, forge));
    }
    app.update(cx, |app, cx| {
        app.set_issues_fixture(crate::ui::create_from::testing::two_organizations(), cx);
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            TrackersEvent::Resubscribed {
                issues: crate::ui::create_from::testing::multi_org_backlog(),
                freshness: Vec::new(),
            },
        );
        app.trackers.backlog.refreshing = refreshing;
    });
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    let held = held_branch(&app, cx);
    window.defer(cx, move |window, cx| {
        let dialog = crate::ui::create_from::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(tab, sources(&held, forge), selected, window, cx);
        });
    });
    main.into()
}

/// Create from… on the first Project's branches, the second row chosen: its
/// Workspace on its way, or, with `failed`, why it wasn't made.
fn made(
    failed: Option<&'static str>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    let held = held_branch(&app, cx);
    window.defer(cx, move |window, cx| {
        let dialog = crate::ui::create_from::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Branches, sources(&held, None), 1, window, cx);
            dialog.show_made(failed, cx);
        });
    });
    main.into()
}

/// The repository the fixture's forked pull request comes from.
const FORKED: &str = "a-contributor/ensemblr";

/// Create from… on the first Project's pull requests, the one from another
/// repository asking before it is run.
fn fork_question(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
    let held = held_branch(&app, cx);
    window.defer(cx, move |window, cx| {
        let dialog = crate::ui::create_from::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::PullRequests, sources(&held, None), 3, window, cx);
            let asks = Failure::ForkAsks {
                number: 91,
                repository: Some(FORKED.to_owned()),
                author: "a-contributor".to_owned(),
                commit: CommitId::from_bytes([0xf1; 20]),
            };
            dialog.ask(asks, cx);
        });
    });
    main.into()
}

/// The branch the first Workspace has.
fn held_branch(app: &Entity<AppState>, cx: &App) -> String {
    app.read(cx)
        .store()
        .workspace(workspace_id(1))
        .map(|workspace| workspace.branch.to_string())
        .unwrap_or_default()
}

/// The first Project's branches and pull requests (merge requests on
/// GitLab), `held` among them.
fn sources(held: &str, forge: Option<Forge>) -> (Vec<BranchInfo>, Vec<PullRequestInfo>) {
    let branch = |name: &str, local: bool, default: bool| BranchInfo {
        name: name.to_owned(),
        local,
        remote: true,
        default,
        checked_out: false,
        updated: 0,
    };
    let pull = |number: u64, title: &str, author: &str, head: &str| PullRequestInfo {
        number,
        title: title.to_owned(),
        author: author.to_owned(),
        head: head.to_owned(),
        base: "master".to_owned(),
        url: if forge == Some(Forge::Gitlab) {
            format!("https://gitlab.com/you/ensemblr/-/merge_requests/{number}")
        } else {
            format!("https://github.com/you/ensemblr/pull/{number}")
        },
        draft: number == 96,
        state: ensemblr_client::PullRequestState::Open,
        cross_repository: number == 91,
        head_repository: (number == 91).then(|| FORKED.to_owned()),
        updated_at: "2026-10-28T12:00:00Z".to_owned(),
        forge,
    };
    let branches = vec![
        branch("master", true, true),
        branch("you/project-menu", true, false),
        branch(held, true, false),
        branch("dependabot/cargo/tokio-1.48", false, false),
    ];
    let pulls = vec![
        pull(
            97,
            "Drop the Account file before reporting a sign-out",
            "you",
            "you/sign-out",
        ),
        pull(96, "QA pass 3: the project menu", "you", "you/project-menu"),
        pull(95, "Keep the sidebar's order across restarts", "sam", held),
        pull(91, "Fix a typo in the README", "a-contributor", "patch-1"),
    ];
    (branches, pulls)
}

/// A crowded main window shared by the sidebar overlays.
pub(super) fn main_window(chrome: Chrome, window: &mut Window, cx: &mut App) -> Entity<MainWindow> {
    let app = cx.new(|_| crowded());
    // Twice the issues the list shows, so the Issues tab scrolls.
    app.update(cx, |app, _| {
        crate::state::trackers::receive(
            &mut app.trackers.backlog,
            TrackersEvent::Resubscribed {
                issues: crate::ui::create_from::testing::long_backlog(),
                freshness: Vec::new(),
            },
        );
    });
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
}
