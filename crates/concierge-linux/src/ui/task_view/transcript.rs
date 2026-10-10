//! The history as text to select and copy: Ctrl+A selects the message
//! under the pointer, Select All in a message's menu selects that message,
//! and the button under Claude's answer copies it.

use gpui::base::TextSelection;
use gpui::{
    App, ClipboardItem, Context, InteractiveElement as _, IntoElement, KeyBinding, MouseButton,
    ParentElement as _, StyleRefinement, Styled as _, Window, actions, div, px,
};
use gpui_component::GlobalState;
use gpui_component::message_scroller::MessageScroller;

use crate::model::timeline::Item;
use crate::state::diagnostics::COPIED_FOR;
use crate::ui::task_view::history::render_row;
use crate::ui::task_view::{ROW_GAP, TaskView};

/// The key context of the history, where Ctrl+A selects a message.
const TRANSCRIPT: &str = "Transcript";

actions!(
    transcript,
    [
        /// Selects all of the message under the pointer.
        SelectMessage
    ]
);

/// Binds the history's keys. Ctrl+C needs no binding of its own: the
/// window's root copies whatever text is selected.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("ctrl-a", SelectMessage, Some(TRANSCRIPT))]);
}

impl TaskView {
    /// Puts Claude's answer at `item` on the clipboard as the Markdown it
    /// wrote, and says so on its button for a moment.
    pub(crate) fn copy_answer(&mut self, item: usize, cx: &mut Context<'_, Self>) {
        let Some(Item::Message { text, .. }) = self.model.read(cx).timeline().items().get(item)
        else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        self.copied = Some(item);
        self.clearing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _gone = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Selects all of the message at `item`, and nothing else.
    pub(crate) fn select_message(
        &mut self,
        item: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        TextSelection::clear(window, cx);
        if self.messages.select_all(item, cx) {
            cx.notify();
        }
    }

    /// Selects Claude's newest answer to a turn that is over, for a look at
    /// how a selected message draws.
    #[cfg(test)]
    pub(crate) fn select_newest_answer(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(item) = self.newest_answer {
            self.select_message(item, window, cx);
        }
    }

    /// Ctrl+A in the history: selects the message under the pointer. With
    /// the pointer over none, the key goes on to whatever else takes it.
    fn select_pointed(
        &mut self,
        _: &SelectMessage,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match self.pointed.get() {
            Some(item) => self.select_message(item, window, cx),
            None => cx.propagate(),
        }
    }

    /// The history. A press in it that no control takes gives it the
    /// keyboard, as clicking into a page does.
    pub(super) fn history(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let focus = self.history_focus.clone();
        div()
            .size_full()
            .key_context(TRANSCRIPT)
            .track_focus(&self.history_focus)
            .on_action(cx.listener(Self::select_pointed))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if !GlobalState::is_text_selection_suppressed(cx) {
                    window.focus(&focus, cx);
                }
            })
            .child(
                MessageScroller::new("timeline", self.rows.clone(), move |index, _, cx| {
                    render_row(&view, index, cx)
                })
                .with_row_style(StyleRefinement::default().pb(px(ROW_GAP)))
                .size_full(),
            )
    }
}
