//! The sidebar scenes (phase 7, Builder B): the footer's health popover
//! and a Workspace row's menu, from the command table (plan §4.1 #6, #7);
//! a Project header's menu and its Create from… on pull requests, on
//! branches and on a Backlog long enough to scroll, its search focused.

use ensemblr_client::integrations::TrackersEvent;
use ensemblr_client::{BranchInfo, ForgeInfo, PullRequestInfo, WorkspacesEvent};
use ensemblr_core::forge::{Forge, ForgeCapabilities};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window, point, px};

use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::model::create_from::Tab;
use crate::model::workspaces::testing::{project_id, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Every sidebar scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("sidebar-scrollbar", scrollbar),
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
        scene(
            "create-from-gitlab-merge-requests-empty",
            |chrome, window, cx| gitlab_empty(chrome, window, cx),
        ),
        scene("create-from-branches", |chrome, window, cx| {
            create_from(Tab::Branches, 2, false, chrome, window, cx)
        }),
        scene("create-from-issues", |chrome, window, cx| {
            create_from(Tab::Issues, 0, false, chrome, window, cx)
        }),
        // Opening it reads the issues again: the cached ones show, Refresh turns.
        scene("create-from-issues-refreshing", |chrome, window, cx| {
            create_from(Tab::Issues, 0, true, chrome, window, cx)
        }),
        scene("create-from-creating", |chrome, window, cx| {
            made(None, chrome, window, cx)
        }),
        scene("create-from-failed", |chrome, window, cx| {
            let why = "you/project-menu is checked out in another worktree.";
            made(Some(why), chrome, window, cx)
        }),
    ]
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

/// Opens the health popover on a fixture's Main window.
pub(super) fn health_open(main: Entity<MainWindow>, cx: &mut App) -> AnyView {
    let sidebar = main.read(cx).sidebar().clone();
    sidebar.update(cx, |sidebar, cx| sidebar.set_health_open(true, cx));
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
        app.set_linear_fixture(crate::ui::create_from::testing::two_organizations(), cx);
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
