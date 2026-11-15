//! The composer's Connectors panel (ADR 0145): its facts, read from the
//! open tab's Session, and the request that sets one. The composer's own
//! facts carry them, so it redraws when the list changes.

use ensemblr_core::connector::ConnectorSetting;
use gpui::{AnyWindowHandle, App, Entity};

use crate::model::agent::connectors::Connectors;
use crate::state::chat::composer::ComposerState;

/// The panel's facts for `composer`'s tab: `None` for a draft tab.
pub(crate) fn facts(composer: &Entity<ComposerState>, cx: &App) -> Option<Connectors> {
    let state = composer.read(cx);
    let detail = state
        .timeline()
        .and_then(|timeline| timeline.read(cx).detail());
    Connectors::of(state.tab(), state.app().read(cx).store(), detail)
}

/// Sets `server` to `setting` in `composer`'s Session. The daemon's
/// answer comes back through the Session's detail, so nothing is folded
/// here; a refusal is said in `window`.
pub(crate) fn set(
    composer: &Entity<ComposerState>,
    server: String,
    setting: ConnectorSetting,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let (app, tab) = {
        let state = composer.read(cx);
        (state.app().clone(), state.tab())
    };
    let crate::model::chat::TabKey::Session(session) = tab else {
        return;
    };
    super::modes::request(
        &app,
        Some(session),
        window,
        cx,
        move |client| async move { client.set_session_connector(session, server, setting).await },
        |_, _| {},
    );
}
