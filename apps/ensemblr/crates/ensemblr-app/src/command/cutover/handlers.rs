//! The window handler for opening the cutover review.

use gpui::{Div, Entity};

use super::{CutoverCommand, ReviewCutover};
use crate::command::handlers::on;
use crate::command::{CommandId, Ctx};
use crate::state::app::AppState;

pub(crate) fn attach(root: Div, ctx: &Ctx, app: &Entity<AppState>) -> Div {
    let app = app.clone();
    on(
        root,
        CommandId::Cutover(CutoverCommand::Review),
        ctx,
        move |_: &ReviewCutover, _, cx| crate::state::cutover::open(&app, cx),
    )
}
