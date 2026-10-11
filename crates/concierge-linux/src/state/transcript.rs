//! [`Messages`]: the text of the Task's messages as the history shows it,
//! one `TextViewState` per message. The Task view keeps them while it lives,
//! so a message keeps its selection when it scrolls away and back, and the
//! view can select a message whole.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{App, AppContext as _, Entity};
use gpui_component::text::TextViewState;

use crate::model::transcript::verbatim;

/// How a message's text is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// As Markdown: Claude's answers and what a command printed.
    Markdown,
    /// Exactly as it was typed: the user's messages.
    Verbatim,
}

struct Held {
    text: String,
    shown: Shown,
    state: Entity<TextViewState>,
}

/// The messages' text, by the index of their item in the timeline. Cloning
/// it shares it, so a row can read it while the history draws.
#[derive(Clone, Default)]
pub(crate) struct Messages(Rc<RefCell<HashMap<usize, Held>>>);

impl Messages {
    /// The selectable text of the message at `item`, made the first time it
    /// is asked for and again if its text changed.
    pub(crate) fn state(
        &self,
        item: usize,
        text: &str,
        shown: Shown,
        cx: &mut App,
    ) -> Entity<TextViewState> {
        if let Some(held) = self
            .0
            .borrow()
            .get(&item)
            .filter(|held| held.text == text && held.shown == shown)
        {
            return held.state.clone();
        }
        let source = match shown {
            Shown::Markdown => text.to_owned(),
            Shown::Verbatim => verbatim(text),
        };
        let state = cx.new(|cx| TextViewState::markdown(&source, cx).selectable(true));
        self.0.borrow_mut().insert(
            item,
            Held {
                text: text.to_owned(),
                shown,
                state: state.clone(),
            },
        );
        state
    }

    /// Selects all of the message at `item`. False when the history hasn't
    /// shown it yet, so there is nothing to select.
    pub(crate) fn select_all(&self, item: usize, cx: &mut App) -> bool {
        let state = self.0.borrow().get(&item).map(|held| held.state.clone());
        state.is_some_and(|state| {
            state.update(cx, TextViewState::select_all);
            true
        })
    }

    /// Forgets every message, after the history was read again and its
    /// items may have moved.
    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}
