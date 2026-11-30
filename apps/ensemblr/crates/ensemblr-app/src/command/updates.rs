//! Phase 25's local restart command.

use gpui::{App, Div, Entity, actions};

use super::{
    Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope, handlers::on,
};
use crate::state::app::AppState;

actions!(ensemblr, [RestartToUpdate]);

/// The menu and palette entry for the current Machine's ready update.
pub(crate) const COMMANDS: &[Command] = &[Command {
    id: CommandId::RestartToUpdate,
    places: &[(MenuPlace::App, 2)],
    keys: Keys::None,
    scope: Scope::Window,
}];

/// The command is live when this window can ask its local daemon to install.
pub(crate) fn availability(ctx: &Ctx) -> Availability {
    if ctx.window_open && ctx.update_ready {
        Availability::Live
    } else if ctx.update_busy {
        Availability::Disabled(DisabledReason::UpdateBusy)
    } else {
        Availability::Disabled(DisabledReason::UpdateUnavailable)
    }
}

/// Attaches the same local restart handler used by Settings and the main notice.
pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let app = app.clone();
    on(
        root,
        CommandId::RestartToUpdate,
        ctx,
        move |_: &RestartToUpdate, window, cx| {
            if let Some((controls, version)) = ready(&app, cx) {
                controls.update(cx, |controls, cx| {
                    controls.restart(version, window.window_handle(), cx);
                });
            }
        },
    )
}

/// Returns the local update controller and its latest actionable version.
fn ready(
    app: &Entity<AppState>,
    cx: &App,
) -> Option<(Entity<crate::state::updates::LocalUpdates>, String)> {
    let controls = app.read(cx).updates()?;
    Some((
        controls.clone(),
        controls.read(cx).available_restart()?.to_owned(),
    ))
}
