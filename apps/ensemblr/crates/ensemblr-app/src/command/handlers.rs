//! Where commands' handlers attach (phase 7, Builder B). [`on`] is the one
//! way a Window- or Workspace-scope handler is attached, so a command's
//! action is available exactly when [`super::availability`] says it is
//! live; [`attach`] puts every handler the data, sidebar and Board own on
//! the Main window's root, and [`app_actions`] registers the App-scope
//! ones they own. The shell (Builder A) attaches `NextRegion`,
//! `PreviousRegion` and `Dismiss` with [`on`]; the start (Builder C)
//! registers `ShowMainWindow`, `OpenAtLogin`, `About`, `HideApp`,
//! `HideOthers`, `ShowAll`, `Quit` and `StopAllAndQuit`.

use gpui::prelude::FluentBuilder;
use gpui::{Action, App, Div, Entity, InteractiveElement, Window};

use super::{CommandId, Ctx, availability};
use crate::state::app::AppState;
use crate::state::layout::Layout;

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
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>, layout: &Entity<Layout>) -> Div {
    let _ = (root, ctx, app, layout);
    unimplemented!("phase 7, Builder B")
}

/// Registers the App-scope handlers of the commands the data owns:
/// `NewWorkspace` and `OpenProject`.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn app_actions(app: &Entity<AppState>, cx: &mut App) {
    let _ = (app, cx);
    unimplemented!("phase 7, Builder B")
}
