//! B7's scenes: several Environments in the sidebar and on the Board, the
//! composer's Environment picker and the clone it shows in place (phase 19,
//! part B §10.5).

use ensemblr_client::{Older, WorkspacesEvent};
use ensemblr_core::{BoardColumn, EnvironmentId};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use crate::model::Connection;
use crate::model::chat::TabKey;
use crate::model::environment_picker::Switching;
use crate::model::workspaces::Everything;
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::ui::chat::composer::ComposerView;
use crate::ui::main_window::MainWindow;
use crate::ui::sidebar::OpenPopover;
use crate::ui::snapshots::chat::composer::chat_window;
use crate::ui::snapshots::{Chromes, Scene, fixtures};

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("environment-sidebar", sidebar),
        scene("environment-pinned-missing", pinned_missing),
        scene("environment-popover", popover),
        scene("environment-board", board),
        scene("environment-picker", |chrome, window, cx| {
            picker(false, None, chrome, window, cx)
        }),
        scene("environment-picker-open", |chrome, window, cx| {
            picker(true, None, chrome, window, cx)
        }),
        scene("environment-cloning", |chrome, window, cx| {
            picker(false, Some(cloning()), chrome, window, cx)
        }),
    ]
}

fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

/// The Project the Workspaces below share, on every Environment.
const ORIGIN: &str = "github.com/you/ensemblr";

/// A Workspace nothing has happened in, on the own Environment.
const UNTOUCHED: u128 = 300;

/// What the second Environment holds: a clone of the shared Project, a
/// Project only it has, and Workspaces in both.
fn remote() -> Everything {
    let mut clone = project(101, "ensemblr");
    clone.origin = Some(ORIGIN.to_owned());
    let mut review = workspace(101, 101, "Rework the picker menu");
    review.column = BoardColumn::InReview;
    let mut notes = workspace(103, 102, "Draft the launch post");
    notes.column = BoardColumn::Backlog;
    Everything {
        projects: vec![clone, project(102, "launch-notes")],
        workspaces: vec![
            review,
            workspace(102, 101, "Check the sidebar marks"),
            notes,
        ],
        ..Everything::default()
    }
}

/// The crowded fixtures with the own Environment named, a second one
/// connected, a third that can't be reached and a fourth that needs an
/// update.
fn several() -> AppState {
    let mut app = fixtures::crowded();
    let shared = app.store().project(project_id(1)).cloned();
    if let Some(mut info) = shared {
        info.origin = Some(ORIGIN.to_owned());
        app.fold(Feed::Event(WorkspacesEvent::ProjectChanged(info)));
    }
    app.with_own_environment(env(1))
        .with_ready_environment(env(2), "Studio server", remote())
        .with_environment_down(
            env(3),
            "Build box",
            Connection::Unreachable,
            None,
            vec!["ssh: connect to host build.example.com port 22: Operation timed out".to_owned()],
        )
        .with_environment_down(
            env(4),
            "Old laptop",
            Connection::Incompatible,
            Some(Older::Environment),
            Vec::new(),
        )
}

/// [`several`] with one more, an untouched Workspace of the shared Project
/// selected, its draft in front.
fn untouched() -> AppState {
    let mut app = several();
    app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(
        UNTOUCHED,
        1,
        "New workspace",
    ))));
    let mut app = app.selecting(workspace_id(UNTOUCHED));
    let tabs = app
        .chat_mut()
        .workspaces
        .entry(workspace_id(UNTOUCHED))
        .or_default();
    tabs.drafts.push(9_001);
    tabs.active = Some(TabKey::Draft(9_001));
    app
}

fn main_window(
    app: AppState,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> Entity<MainWindow> {
    let app = cx.new(|_| app);
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
}

/// Two Environments' Workspaces under one header each, the Machine on every
/// row, and the globe in the footer, badged for the one that needs an update.
fn sidebar(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main_window(several(), chrome, window, cx).into()
}

/// A pinned row whose worktree is gone, beside its Environment's chip and
/// its running glyph: the Project's name stays before the error.
fn pinned_missing(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = several();
    if let Some(mut gone) = app.store().workspace(workspace_id(12)).cloned() {
        gone.state = ensemblr_client::WorkState::Missing;
        app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(gone)));
    }
    main_window(app, chrome, window, cx).into()
}

/// The globe's popover: every Environment, a sleeping one greyed with `ssh`'s
/// words under it, the one that needs an update with what to do. `chrome`,
/// `window` and `cx` make the Main window it returns.
fn popover(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let main = main_window(several(), chrome, window, cx);
    let sidebar = main.read(cx).sidebar().clone();
    sidebar.update(cx, |sidebar, cx| {
        sidebar.set_popover_open(OpenPopover::Environments, true, cx);
    });
    main.into()
}

/// Cards of both Environments, each marked.
fn board(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    crate::ui::snapshots::board::on_board(several(), |_, _| {}, chrome, window, cx)
}

/// An untouched Workspace's draft composer: the Environment beside the
/// model, its menu open when `open`, and `switching` in progress.
fn picker(
    open: bool,
    switching: Option<Switching>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut app = untouched();
    if let Some(switching) = switching {
        app.set_switching(workspace_id(UNTOUCHED), switching);
    }
    chat_window(app, None, chrome, window, cx, move |_, composer, _, cx| {
        if open && let Some(composer) = composer {
            composer.update(cx, ComposerView::show_environment_menu);
        }
    })
}

/// The Project being cloned to the second Environment.
fn cloning() -> Switching {
    Switching {
        to: Some(env(2)),
        to_name: "Studio server".to_owned(),
        cloning: true,
        error: None,
    }
}
