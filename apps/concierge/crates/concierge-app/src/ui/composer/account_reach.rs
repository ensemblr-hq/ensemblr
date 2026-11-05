//! The strip above the Composer that says a message takes files from
//! another Account's things to the Task's Sync server (ADR 0097): "This
//! message takes 2 files from ada@home.example to sync.work.example." It
//! names where they go and doesn't stop the message.

use gpui::assets::IconName as Lucide;
use gpui::{AnyElement, App, Entity};

use super::strip::warning_strip;
use crate::state::composer::ComposerState;

/// The strip, or `None` when the message takes nothing from another
/// Account.
pub(super) fn strip(state: &Entity<ComposerState>, cx: &App) -> Option<AnyElement> {
    let line = state.read(cx).reach()?.to_owned();
    Some(warning_strip(
        "account-reach",
        Lucide::CircleUser,
        line,
        None,
        cx,
    ))
}
