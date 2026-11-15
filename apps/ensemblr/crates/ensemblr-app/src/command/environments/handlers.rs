//! The window handlers of phase 19's commands. Each calls its part's
//! function, a no-op until that part lands; the commands are Disabled until
//! then, so `on` registers none of them.

use gpui::{Div, Entity};

use super::{
    AddEnvironment, AddToFleet, CopySettings, CopySignIn, EnvironmentCommand, FleetSettings,
    ManageEnvironments, MoveTo, ReconnectEnvironments, RemoveFromFleet, SwitchEnvironment,
};
use crate::command::handlers::on;
use crate::command::{CommandId, Ctx};
use crate::state::app::AppState;

mod copy;
mod fleet;
mod moving;
mod picker;
mod settings;

pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let id = CommandId::Environment;
    let root = on(root, id(EnvironmentCommand::Add), ctx, {
        let app = app.clone();
        move |_: &AddEnvironment, window, cx| settings::add(&app, window, cx)
    });
    let root = on(root, id(EnvironmentCommand::Manage), ctx, {
        let app = app.clone();
        move |_: &ManageEnvironments, _, cx| settings::manage(&app, cx)
    });
    let root = on(root, id(EnvironmentCommand::Reconnect), ctx, {
        let app = app.clone();
        move |_: &ReconnectEnvironments, _, cx| settings::reconnect(&app, cx)
    });
    let root = on(root, id(EnvironmentCommand::Switch), ctx, {
        let app = app.clone();
        move |_: &SwitchEnvironment, _, cx| picker::switch(&app, cx)
    });
    let root = on(root, id(EnvironmentCommand::CopySettings), ctx, {
        let app = app.clone();
        move |_: &CopySettings, window, cx| copy::copy_settings(&app, window, cx)
    });
    let root = on(root, id(EnvironmentCommand::CopySignIn), ctx, {
        let app = app.clone();
        move |_: &CopySignIn, window, cx| copy::copy_sign_in(&app, window, cx)
    });
    let root = on(root, id(EnvironmentCommand::MoveTo), ctx, {
        let app = app.clone();
        move |_: &MoveTo, window, cx| moving::move_to(&app, window, cx)
    });
    let root = on(root, id(EnvironmentCommand::AddToFleet), ctx, {
        let app = app.clone();
        move |_: &AddToFleet, _, cx| fleet::add(&app, cx)
    });
    let root = on(root, id(EnvironmentCommand::RemoveFromFleet), ctx, {
        let app = app.clone();
        move |_: &RemoveFromFleet, window, cx| fleet::remove(&app, window, cx)
    });
    on(root, id(EnvironmentCommand::FleetSettings), ctx, {
        let app = app.clone();
        move |_: &FleetSettings, _, cx| settings::manage_fleet(&app, cx)
    })
}
