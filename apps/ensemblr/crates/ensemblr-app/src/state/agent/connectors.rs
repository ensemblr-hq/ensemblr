//! The composer's Connectors panel (ADR 0145): its facts, read from the
//! open tab's Session, the request that sets one, and the watch that
//! tells the composer, a cached view, when its Session's list changes.

use ensemblr_core::connector::ConnectorSetting;
use gpui::{AnyWindowHandle, App, Context, Entity, Subscription, WeakEntity};

use crate::model::agent::connectors::Connectors;
use crate::state::chat::composer::ComposerState;

/// The panel's facts for `composer`'s tab, once its Session lists them.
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
        window,
        cx,
        move |client| async move { client.set_session_connector(session, server, setting).await },
        |_, _| {},
    );
}

/// Tells one composer when its tab's Connectors change.
///
/// shortcut: the composer's own `Facts` don't carry the Connectors, so
/// this watch notifies it, as `ModesWatch` does for the modes. Delete it
/// once `ui::chat::composer::Facts` holds them.
pub(crate) struct ConnectorsWatch {
    composer: WeakEntity<ComposerState>,
    seen: Option<Connectors>,
    _subscriptions: Vec<Subscription>,
}

impl ConnectorsWatch {
    /// Watches `composer`'s tab.
    pub(crate) fn new(composer: &Entity<ComposerState>, cx: &mut Context<'_, Self>) -> Self {
        let state = composer.read(cx);
        let (app, timeline) = (state.app().clone(), state.timeline().cloned());
        let mut subscriptions = vec![cx.observe(&app, |this, _, cx| this.refresh(cx))];
        if let Some(timeline) = timeline {
            subscriptions.push(cx.observe(&timeline, |this, _, cx| this.refresh(cx)));
        }
        Self {
            composer: composer.downgrade(),
            seen: facts(composer, cx),
            _subscriptions: subscriptions,
        }
    }

    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let Some(composer) = self.composer.upgrade() else {
            return;
        };
        let now = facts(&composer, cx);
        if now != self.seen {
            self.seen = now;
            composer.update(cx, |_, cx| cx.notify());
        }
    }
}
