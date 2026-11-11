//! Closing a chat tab asks first when it would lose something: a turn
//! still running, its queue, or text not sent. A sub-agent's tab that is
//! working doesn't close at all, from its ×, its menu or Close Tab.

use ensemblr_ui::dialog::{Question, confirm};
use gpui::{App, Entity, Window};
use gpui_component::button::ButtonVariant;

use crate::model::chat::TabKey;
use crate::model::chat::tabs::CloseLoss;
use crate::state::chat::tabs::TabsModel;
use crate::strings::chat::tabs as words;

/// Closes `key`'s tab, asking first when that would lose something. A
/// sub-agent's tab that is working stays.
pub(crate) fn ask_to_close(
    tabs: &Entity<TabsModel>,
    key: TabKey,
    window: &mut Window,
    cx: &mut App,
) {
    if !tabs.read(cx).can_close(key, cx) {
        return;
    }
    let Some(loss) = tabs.read(cx).close_loss(key, cx) else {
        tabs.update(cx, |tabs, cx| tabs.close(key, cx));
        return;
    };
    let tabs = tabs.clone();
    confirm(
        question(loss),
        move |cx| tabs.update(cx, |tabs, cx| tabs.close(key, cx)),
        window,
        cx,
    );
}

/// The question before closing a tab that would lose `loss`.
pub(crate) fn question(loss: CloseLoss) -> Question {
    Question {
        title: words::CLOSE_QUESTION.into(),
        description: words::close_loss(loss).into(),
        ok: words::CLOSE_ANYWAY.into(),
        variant: ButtonVariant::Danger,
    }
}

/// Close Tab (⌘W): a preview closes at once, a chat tab asks first when
/// closing it would lose something, and a working sub-agent's does nothing.
pub(crate) fn close_front(tabs: &Entity<TabsModel>, window: &mut Window, cx: &mut App) {
    match tabs.read(cx).front_chat_tab() {
        Some(key) => ask_to_close(tabs, key, window, cx),
        None => tabs.update(cx, TabsModel::close_front),
    }
}
