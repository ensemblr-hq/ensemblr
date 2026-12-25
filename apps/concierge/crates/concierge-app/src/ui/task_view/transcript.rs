//! The history as text to select and copy: Ctrl+A (⌘A on macOS) selects the
//! message under the pointer, Select All in a message's menu selects that
//! message, and the button under Claude's answer copies it.

use gpui::base::TextSelection;
use gpui::{
    ClipboardItem, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_component::input::SelectAll;
use gpui_component::message_scroller::MessageScroller;

use crate::model::timeline::Item;
use crate::state::diagnostics::COPIED_FOR;
use crate::ui::task_view::TaskView;
use crate::ui::task_view::history::render_row;

/// The key context of the history.
const TRANSCRIPT: &str = "Transcript";

impl TaskView {
    /// Puts Claude's answer at `item` on the clipboard, as the Markdown it
    /// wrote or, when `plain`, as plain text, and says so on its button for
    /// a moment.
    pub(crate) fn copy_answer(&mut self, item: usize, plain: bool, cx: &mut Context<'_, Self>) {
        let Some(Item::Message { text, .. }) = self.model.read(cx).timeline().items().get(item)
        else {
            return;
        };
        let copied = if plain {
            ensemblr_ui::timeline::words::plain_text(text)
        } else {
            text.clone()
        };
        cx.write_to_clipboard(ClipboardItem::new_string(copied));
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
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn select_newest_answer(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(item) = self.history.newest_answer() {
            self.select_message(item, window, cx);
        }
    }

    /// Ctrl+A (⌘A on macOS) in a message, which a click into it gave the
    /// keyboard:
    /// selects the message under the pointer, which may be another. With
    /// the pointer over none, the message with the keyboard selects itself.
    fn select_pointed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(item) = self.pointed.get() {
            self.select_message(item, window, cx);
            cx.stop_propagation();
        }
    }

    /// The history. It takes no keyboard of its own: a click into a
    /// message gives that message the keyboard, and a click anywhere else,
    /// such as on a tool call's row, leaves it where it was.
    pub(super) fn history(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let probe = self.rail.read(cx).probe();
        let last = self.history.rows().len().saturating_sub(1);
        div()
            .relative()
            .size_full()
            .key_context(TRANSCRIPT)
            .capture_action(cx.listener(|this, _: &SelectAll, window, cx| {
                this.select_pointed(window, cx);
            }))
            // The rail measures where the reader is: the viewport first, then
            // each row the list lays out.
            .child(probe.viewport())
            .child(
                MessageScroller::new("timeline", self.rows.clone(), move |index, _, cx| {
                    // The room above the first row and under the last is the
                    // rows', not the list's: the wheel stops short of a
                    // list's padding (docs/gpui.md, "Timeline").
                    div()
                        .when(index == 0, Styled::pt_2)
                        .when(index == last, |row| {
                            row.pb_2().debug_selector(|| "history-last".to_owned())
                        })
                        .child(probe.row(index, render_row(&view, index, cx)))
                        .into_any_element()
                })
                // The rows' room comes from the shared timeline's spacing
                // (`ensemblr_ui::timeline::spacing`) and gutter, not the
                // scroller's own 32 px between rows and 12 px at the sides:
                // so the rows share their edges with the footer's cards and
                // composer.
                .with_row_style(StyleRefinement::default().pb(px(0.)).px(px(0.)))
                .with_list_style(StyleRefinement::default().py(px(0.)))
                .size_full(),
            )
            .child(ensemblr_ui::timeline::rail::watch(&self.rail, cx))
            .child(self.rail.clone())
    }
}
