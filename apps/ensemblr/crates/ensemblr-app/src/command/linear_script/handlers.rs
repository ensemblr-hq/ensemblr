//! The window handler for Set Up Linear Work on Issue.
use gpui::{Div, Entity};

use super::{LinearScriptCommand, SetUpLinearScript};
use crate::command::handlers::on;
use crate::command::{CommandId, Ctx};
use crate::state::app::AppState;
use crate::state::linear_script::Asker;

/// Attaches the handler to the Main window's `root`.
///
/// `root` is the window's root element, `ctx` what commands read, `app` the
/// app's state. Returns `root` with the handler on it.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let app = app.clone();
    on(
        root,
        CommandId::LinearScript(LinearScriptCommand::SetUp),
        ctx,
        move |_: &SetUpLinearScript, window, cx| {
            let handle = window.window_handle();
            app.update(cx, |app, cx| {
                app.set_up_linear_script(Asker::Command(handle), false, cx);
            });
        },
    )
}
