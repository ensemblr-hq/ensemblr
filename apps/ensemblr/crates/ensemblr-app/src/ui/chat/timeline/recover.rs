//! The recoveries a failure row runs without the composer (phase 23): the
//! provider's status page, Settings, the model picker, the modes and
//! Restart. Each goes through the command or the open-URL path the app
//! already has.

use gpui::{App, Entity, Window};

use super::row;
use crate::command::chat::ToggleModelPicker;
use crate::command::failures::RestartAgent;
use crate::command::settings::OpenSettingsPane;
use crate::model::chat::TabKey;
use crate::model::chat::failure::{Recovery, status_page};
use crate::state::chat::timeline::SessionTimeline;
use ensemblr_core::setup::SettingsPane;

/// Runs `recovery` for `timeline`'s Session and says whether it did: the
/// composer's recoveries (Continue, Retry, Edit prompt, New Session, Open
/// Connectors) are left to it.
pub(super) fn run(
    recovery: Recovery,
    timeline: &Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    match recovery {
        Recovery::StatusPage => {
            let page = row::agent(timeline.read(cx), cx).and_then(status_page);
            if let Some(page) = page {
                cx.open_url(page);
            }
        }
        Recovery::SwitchModel => window.dispatch_action(Box::new(ToggleModelPicker), cx),
        Recovery::OpenDiagnostics => open_pane(SettingsPane::Diagnostics, window, cx),
        Recovery::OpenSetup | Recovery::SignIn => open_pane(SettingsPane::Harnesses, window, cx),
        Recovery::TurnOffPlanMode => turn_off(timeline, true, window, cx),
        Recovery::TurnOffAfk => turn_off(timeline, false, window, cx),
        Recovery::Restart => window.dispatch_action(Box::new(RestartAgent), cx),
        _ => return false,
    }
    true
}

/// Shows Settings' `pane`.
fn open_pane(pane: SettingsPane, window: &mut Window, cx: &mut App) {
    window.dispatch_action(Box::new(OpenSettingsPane { pane }), cx);
}

/// Sets the Session's Plan Mode (`plan`) or AFK off, whatever it is now,
/// so a late click never turns it on.
fn turn_off(timeline: &Entity<SessionTimeline>, plan: bool, window: &mut Window, cx: &mut App) {
    let Some(app) = row::app(cx) else {
        return;
    };
    let tab = TabKey::Session(timeline.read(cx).session());
    crate::state::agent::modes::set_mode(&app, tab, plan, false, window.window_handle(), cx);
}
