//! Where commands' handlers attach (phase 7, Builder B). [`on`] is the one
//! way a Window- or Workspace-scope handler is attached, so a command's
//! action is available exactly when [`super::availability`] says it is
//! live; [`attach`] puts every handler the data, sidebar and Board own on
//! the Main window's root, and [`app_actions`] registers the App-scope
//! ones they own. The shell (Builder A) attaches `NextRegion`,
//! `PreviousRegion` and `Dismiss` with [`on`]; the start (Builder C)
//! registers `ShowMainWindow`, `OpenAtLogin`, `HideApp`,
//! `HideOthers`, `ShowAll`, `Quit` and `StopAllAndQuit`.

use ensemblr_core::WorkspaceId;
use gpui::prelude::FluentBuilder;
use gpui::{Action, App, ClipboardItem, Div, Entity, InteractiveElement, Window};

use super::environments::EnvironmentCommand;
use super::{
    ArchiveWorkspace, CardMenu, ChangeBaseBranch, CloseWindow, CommandId, CopyBranchName,
    CreateWorkspaceFrom, Ctx, DeleteWorkspace, JumpToNeedsYou, LockWorkspace, Minimize,
    MoveCardDown, MoveCardLeft, MoveCardRight, MoveCardUp, MoveToColumn, MoveWorkspaceDown,
    MoveWorkspaceUp, NewWorkspace, NextWorkspace, OpenProject, OpenWorkspace, OpenWorkspaceById,
    PinWorkspace, PreviousWorkspace, RenameWorkspace, RestoreWorkspace, Retry, SearchWorkspaces,
    SelectDown, SelectLeft, SelectRight, SelectUp, ShowBoard, ShowHistory, ShowMainWindow,
    ShowShortcuts, ToggleDock, ToggleRightPanel, ToggleSidebar, Zoom, availability,
};
use crate::model::View;
use crate::model::board::Direction;
use crate::model::sidebar;
use crate::state::app::{AppState, Ask};
use crate::state::layout::{Layout, Region, SavedLayout};
use crate::strings::sidebar as words;
use crate::ui::sidebar::dialogs;

/// `element` with `listener` for `id`'s action when `id` is live in `ctx`,
/// and without it otherwise.
pub(crate) fn on<E, A>(
    element: E,
    id: CommandId,
    ctx: &Ctx,
    listener: impl Fn(&A, &mut Window, &mut App) + 'static,
) -> E
where
    E: InteractiveElement + FluentBuilder,
    A: Action,
{
    element.when(availability(id, ctx).is_live(), |element| {
        element.on_action(listener)
    })
}

/// `root`, the Main window's, with every Window- and Workspace-scope
/// handler but the shell's three.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let root = views(root, ctx, app, layout);
    let root = sidebar_order(root, ctx, app, layout);
    let root = regions(root, ctx, layout, app);
    let root = workspace(root, ctx, app);
    let root = archived(root, ctx, app);
    let root = board(root, ctx, app);
    let root = super::terminals::attach(root, ctx, app, layout);
    let root = super::settings::attach(root, ctx, app, layout);
    window(root, ctx)
}

/// Board, History, Needs you, Next and Previous, and Retry.
fn views(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let retry = app.clone();
    let root = on(root, CommandId::Retry, ctx, move |_: &Retry, _, cx| {
        retry.update(cx, AppState::retry);
    });
    let (a, b, c, d) = (app.clone(), app.clone(), app.clone(), app.clone());
    let (l1, l2, l3) = (layout.clone(), layout.clone(), layout.clone());
    let root = on(
        root,
        CommandId::ShowBoard,
        ctx,
        move |_: &ShowBoard, _, cx| {
            a.update(cx, |app, cx| app.show(View::Board, cx));
        },
    );
    let root = on(
        root,
        CommandId::ShowHistory,
        ctx,
        move |_: &ShowHistory, _, cx| {
            b.update(cx, |app, cx| app.show_history(None, cx));
        },
    );
    let root = on(
        root,
        CommandId::JumpToNeedsYou,
        ctx,
        move |_: &JumpToNeedsYou, _, cx| {
            let saved = l1.read(cx).saved().clone();
            c.update(cx, |app, cx| app.jump_to_needs_you(&saved, cx));
        },
    );
    let next = d.clone();
    let root = on(
        root,
        CommandId::NextWorkspace,
        ctx,
        move |_: &NextWorkspace, _, cx| {
            let saved = l2.read(cx).saved().clone();
            next.update(cx, |app, cx| app.step(&saved, true, cx));
        },
    );
    on(
        root,
        CommandId::PreviousWorkspace,
        ctx,
        move |_: &PreviousWorkspace, _, cx| {
            let saved = l3.read(cx).saved().clone();
            d.update(cx, |app, cx| app.step(&saved, false, cx));
        },
    )
}

/// Moving the selected Workspace up or down its Project, or the pinned
/// group (view state).
fn sidebar_order(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let reorder = |down: bool| {
        let (app, layout) = (app.clone(), layout.clone());
        move |cx: &mut App| {
            let Some(target) = app.read(cx).target() else {
                return;
            };
            let (app, saved) = (app.read(cx), layout.read(cx).saved());
            let projects = app.projects(saved);
            let moved = sidebar::moved(app.store(), &projects, saved, target, down);
            if let Some(moved) = moved {
                layout.update(cx, |layout, cx| {
                    layout.update(|saved| sidebar::keep(saved, &projects, moved), cx);
                });
            }
        }
    };
    let (down, up) = (reorder(true), reorder(false));
    let root = on(
        root,
        CommandId::MoveWorkspaceDown,
        ctx,
        move |_: &MoveWorkspaceDown, _, cx| down(cx),
    );
    on(
        root,
        CommandId::MoveWorkspaceUp,
        ctx,
        move |_: &MoveWorkspaceUp, _, cx| up(cx),
    )
}

/// The sidebar, the right panel, the dock, and the filter.
fn regions(root: Div, ctx: &Ctx, layout: &Entity<Layout>, app: &Entity<AppState>) -> Div {
    let toggle = |region: Region| {
        let layout = layout.clone();
        move |window: &mut Window, cx: &mut App| {
            let width = window.viewport_size().width;
            layout.update(cx, |layout, cx| layout.toggle(region, width, cx));
        }
    };
    let (sidebar, right) = (toggle(Region::Sidebar), toggle(Region::RightPanel));
    // The dock is the selected Workspace's own, so it's read at the press.
    let (l, a) = (layout.clone(), app.clone());
    let dock = move |window: &mut Window, cx: &mut App| {
        if let Some(workspace) = a.read(cx).selected() {
            let width = window.viewport_size().width;
            l.update(cx, |layout, cx| {
                layout.toggle(Region::Dock(workspace), width, cx);
            });
        }
    };
    let root = on(
        root,
        CommandId::ToggleSidebar,
        ctx,
        move |_: &ToggleSidebar, window, cx| sidebar(window, cx),
    );
    let root = on(
        root,
        CommandId::ToggleRightPanel,
        ctx,
        move |_: &ToggleRightPanel, window, cx| right(window, cx),
    );
    let root = on(
        root,
        CommandId::ToggleDock,
        ctx,
        move |_: &ToggleDock, window, cx| dock(window, cx),
    );
    let (layout, app) = (layout.clone(), app.clone());
    on(
        root,
        CommandId::SearchWorkspaces,
        ctx,
        move |_: &SearchWorkspaces, window, cx| {
            if !layout.read(cx).saved().open.sidebar {
                let width = window.viewport_size().width;
                layout.update(cx, |layout, cx| layout.toggle(Region::Sidebar, width, cx));
            }
            app.update(cx, |_, cx| cx.emit(Ask::SearchWorkspaces));
        },
    )
}

/// What acts on the target Workspace: open, pin, rename, copy, move,
/// archive.
fn workspace(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let target = |app: &Entity<AppState>, cx: &App| app.read(cx).target();
    let a = app.clone();
    let root = on(
        root,
        CommandId::OpenWorkspace,
        ctx,
        move |_: &OpenWorkspace, _, cx| {
            if let Some(workspace) = target(&a, cx) {
                a.update(cx, |app, cx| app.select(workspace, cx));
            }
        },
    );
    let a = app.clone();
    let root = on(
        root,
        CommandId::PinWorkspace,
        ctx,
        move |_: &PinWorkspace, window, cx| {
            if let Some(workspace) = target(&a, cx) {
                run(CommandId::PinWorkspace, &a, workspace, window, cx);
            }
        },
    );
    let a = app.clone();
    let root = on(
        root,
        CommandId::RenameWorkspace,
        ctx,
        move |_: &RenameWorkspace, window, cx| {
            if let Some(workspace) = target(&a, cx) {
                run(CommandId::RenameWorkspace, &a, workspace, window, cx);
            }
        },
    );
    let a = app.clone();
    let root = on(
        root,
        CommandId::ChangeBaseBranch,
        ctx,
        move |_: &ChangeBaseBranch, window, cx| {
            if let Some(workspace) = target(&a, cx) {
                run(CommandId::ChangeBaseBranch, &a, workspace, window, cx);
            }
        },
    );
    let a = app.clone();
    let root = on(
        root,
        CommandId::ArchiveWorkspace,
        ctx,
        move |_: &ArchiveWorkspace, window, cx| {
            if let Some(workspace) = target(&a, cx) {
                run(CommandId::ArchiveWorkspace, &a, workspace, window, cx);
            }
        },
    );
    let a = app.clone();
    let root = on(
        root,
        CommandId::CopyBranchName,
        ctx,
        move |_: &CopyBranchName, window, cx| {
            if let Some(workspace) = target(&a, cx) {
                run(CommandId::CopyBranchName, &a, workspace, window, cx);
            }
        },
    );
    let a = app.clone();
    // Its five columns share one action and one handler.
    let id = CommandId::MoveToColumn(ensemblr_core::BoardColumn::Backlog);
    on(root, id, ctx, move |action: &MoveToColumn, window, cx| {
        if let Some(workspace) = action.workspace.or_else(|| target(&a, cx)) {
            run(
                CommandId::MoveToColumn(action.column),
                &a,
                workspace,
                window,
                cx,
            );
        }
    })
}

/// What acts on an archived Workspace: restore, delete, lock. History's rows
/// run them on their own Workspace; Restore's and Delete's actions take the
/// target, as every Workspace command's action does. The target is always a
/// live Workspace, so Lock's takes the rows ticked in History: none of them
/// is locked, so it locks each.
fn archived(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let a = app.clone();
    let root = on(
        root,
        CommandId::RestoreWorkspace,
        ctx,
        move |_: &RestoreWorkspace, window, cx| {
            if let Some(workspace) = a.read(cx).target() {
                run(CommandId::RestoreWorkspace, &a, workspace, window, cx);
            }
        },
    );
    let a = app.clone();
    let root = on(
        root,
        CommandId::DeleteWorkspace,
        ctx,
        move |_: &DeleteWorkspace, window, cx| {
            if let Some(workspace) = a.read(cx).target() {
                run(CommandId::DeleteWorkspace, &a, workspace, window, cx);
            }
        },
    );
    let a = app.clone();
    on(
        root,
        CommandId::LockWorkspace,
        ctx,
        move |_: &LockWorkspace, window, cx| {
            for workspace in a.read(cx).history_ticked().to_vec() {
                run(CommandId::LockWorkspace, &a, workspace, window, cx);
            }
        },
    )
}

/// Runs a Workspace command on `workspace`: the menus' items, History's
/// buttons and the keys' handlers all come here.
///
/// Changing the base branch does nothing for an archived Workspace, which
/// has no worktree whose base could change.
pub(crate) fn run(
    id: CommandId,
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = Some(window.window_handle());
    let Some(summary) = app.read(cx).store().workspace(workspace).cloned() else {
        return;
    };
    match id {
        CommandId::OpenWorkspace => app.update(cx, |app, cx| app.select(workspace, cx)),
        CommandId::PinWorkspace => {
            app.update(cx, |app, cx| {
                app.set_pinned(workspace, !summary.pinned, handle, cx)
                    .detach();
            });
        }
        CommandId::RenameWorkspace => {
            dialogs::rename(app.clone(), &summary, window, cx);
        }
        CommandId::ChangeBaseBranch if summary.lifecycle == ensemblr_core::Lifecycle::Live => {
            crate::ui::base_picker::open(app, workspace, window, cx);
        }
        CommandId::ArchiveWorkspace => dialogs::archive(app.clone(), &summary, window, cx),
        CommandId::RestoreWorkspace
            if crate::ui::move_to::banner::restore_ask(app, &summary, window, cx) => {}
        CommandId::RestoreWorkspace => {
            app.update(cx, |app, cx| app.restore(workspace, handle, cx).detach());
        }
        CommandId::Environment(EnvironmentCommand::MoveTo) => {
            let _view = crate::ui::move_to::open(app, workspace, window, cx);
        }
        CommandId::DeleteWorkspace => dialogs::delete(app.clone(), &summary, window, cx),
        CommandId::LockWorkspace => {
            app.update(cx, |app, cx| {
                app.set_locked(workspace, !summary.locked, handle, cx)
                    .detach();
            });
        }
        CommandId::CopyBranchName => {
            cx.write_to_clipboard(ClipboardItem::new_string(
                summary.branch.as_str().to_owned(),
            ));
        }
        CommandId::MoveToColumn(column) => {
            app.update(cx, |app, cx| {
                app.set_column(workspace, column, None, handle, cx).detach();
            });
        }
        CommandId::Integrations(super::integrations::IntegrationsCommand::ShowRepoSecrets) => {
            crate::ui::integrations::secrets::show_repo_secrets(app, Some(summary.project), cx);
        }
        CommandId::Settings(command) => super::settings::run(command, app, workspace, window, cx),
        _ => tracing::debug!(?id, "not a Workspace command"),
    }
}

/// The Board's keys: its selection, its moves, its card menu.
fn board(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let ask = |what: Ask| {
        let app = app.clone();
        move |cx: &mut App| app.update(cx, |_, cx| cx.emit(what))
    };
    let (l, r, u, d) = (
        ask(Ask::Select(Direction::Left)),
        ask(Ask::Select(Direction::Right)),
        ask(Ask::Select(Direction::Up)),
        ask(Ask::Select(Direction::Down)),
    );
    let root = on(
        root,
        CommandId::SelectLeft,
        ctx,
        move |_: &SelectLeft, _, cx| l(cx),
    );
    let root = on(
        root,
        CommandId::SelectRight,
        ctx,
        move |_: &SelectRight, _, cx| r(cx),
    );
    let root = on(
        root,
        CommandId::SelectUp,
        ctx,
        move |_: &SelectUp, _, cx| u(cx),
    );
    let root = on(
        root,
        CommandId::SelectDown,
        ctx,
        move |_: &SelectDown, _, cx| d(cx),
    );
    let (l, r, u, d) = (
        ask(Ask::Move(Direction::Left)),
        ask(Ask::Move(Direction::Right)),
        ask(Ask::Move(Direction::Up)),
        ask(Ask::Move(Direction::Down)),
    );
    let root = on(
        root,
        CommandId::MoveCardLeft,
        ctx,
        move |_: &MoveCardLeft, _, cx| l(cx),
    );
    let root = on(
        root,
        CommandId::MoveCardRight,
        ctx,
        move |_: &MoveCardRight, _, cx| r(cx),
    );
    let root = on(
        root,
        CommandId::MoveCardUp,
        ctx,
        move |_: &MoveCardUp, _, cx| u(cx),
    );
    let root = on(
        root,
        CommandId::MoveCardDown,
        ctx,
        move |_: &MoveCardDown, _, cx| d(cx),
    );
    let menu = ask(Ask::CardMenu);
    on(
        root,
        CommandId::CardMenu,
        ctx,
        move |_: &CardMenu, _, cx| menu(cx),
    )
}

/// The window's own: close, minimize, zoom, and the shortcuts.
fn window(root: Div, ctx: &Ctx) -> Div {
    let root = on(
        root,
        CommandId::CloseWindow,
        ctx,
        |_: &CloseWindow, window, _| {
            window.remove_window();
        },
    );
    let root = on(root, CommandId::Minimize, ctx, |_: &Minimize, window, _| {
        window.minimize_window();
    });
    let root = on(root, CommandId::Zoom, ctx, |_: &Zoom, window, _| {
        window.zoom_window();
    });
    on(
        root,
        CommandId::ShowShortcuts,
        ctx,
        |_: &ShowShortcuts, window, cx| {
            dialogs::shortcuts(window, cx);
        },
    )
}

/// Registers the App-scope handlers of the commands the data owns:
/// `NewWorkspace` and `OpenProject`, and `OpenWorkspaceById`, the tray's
/// and a notification's items. Each runs once GPUI's dispatch is over
/// (`docs/gpui.md` §Menus).
pub(crate) fn app_actions(app: &Entity<AppState>, cx: &mut App) {
    let new = app.clone();
    cx.on_action(move |_: &NewWorkspace, cx| {
        let app = new.clone();
        cx.defer(move |cx| new_workspace(&app, cx));
    });
    let from = app.clone();
    cx.on_action(move |_: &CreateWorkspaceFrom, cx| {
        let app = from.clone();
        cx.defer(move |cx| create_workspace_from(&app, cx));
    });
    let open = app.clone();
    cx.on_action(move |_: &OpenProject, cx| {
        let app = open.clone();
        cx.defer(move |cx| open_project(&app, cx));
    });
    super::settings::app_actions(app, cx);
    let by_id = app.clone();
    cx.on_action(move |action: &OpenWorkspaceById, cx| {
        let (app, workspace) = (by_id.clone(), action.workspace);
        cx.defer(move |cx| {
            app.update(cx, |app, cx| app.select(workspace, cx));
            cx.dispatch_action(&ShowMainWindow);
        });
    });
}

/// A new Workspace in the selected Workspace's Project, or the first; with
/// no Project yet, the welcome screen, which offers the ways to add one.
fn new_workspace(app: &Entity<AppState>, cx: &mut App) {
    let project = app.read(cx).project_for_new(&SavedLayout::default());
    let Some(project) = project else {
        app.update(cx, |app, cx| app.show(View::Workspace, cx));
        cx.dispatch_action(&ShowMainWindow);
        return;
    };
    let window = cx.active_window();
    app.update(cx, |app, cx| {
        app.create_workspace(project, window, cx).detach();
    });
}

/// Create from… on the selected Workspace's Project, or the first, in the
/// Main window; with no Project yet, the welcome screen, as
/// [`new_workspace`].
fn create_workspace_from(app: &Entity<AppState>, cx: &mut App) {
    cx.dispatch_action(&ShowMainWindow);
    let project = app.read(cx).project_for_new(&SavedLayout::default());
    let Some(project) = project else {
        app.update(cx, |app, cx| app.show(View::Workspace, cx));
        return;
    };
    let app = app.clone();
    // `ShowMainWindow` opens the window in a deferred step, which runs first.
    cx.defer(move |cx| {
        let Some(window) = crate::app::main_window(cx) else {
            return;
        };
        let _closed = window.update(cx, |_, window, cx| {
            crate::ui::create_from::open(&app, project, window, cx);
        });
    });
}

/// Asks for a checkout and opens it as a Project, on the own Environment or,
/// when the folder browser's choice says so, another.
fn open_project(app: &Entity<AppState>, cx: &mut App) {
    let Some(active) = cx.active_window() else {
        return;
    };
    let app = app.clone();
    let _gone = active.update(cx, |_, window, cx| {
        let handle = window.window_handle();
        let own = crate::state::folders::own(&app, cx);
        let picked = crate::state::folders::pick(
            &app,
            own,
            crate::state::folders::Pick::folder(words::OPEN_PROJECT_PROMPT.get()),
            window,
            cx,
        );
        cx.spawn(async move |cx| {
            let Some(picked) = picked.await else {
                return;
            };
            let Some(path) = picked.paths.into_iter().next() else {
                return;
            };
            cx.update(|cx| {
                crate::state::folders::add_project_at(&app, picked.env, path, Some(handle), cx);
            });
        })
        .detach();
    });
}
