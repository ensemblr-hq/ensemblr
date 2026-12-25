//! The history's rail (`ensemblr_ui::timeline::rail`): a tick per prompt
//! in the left gutter, which jumps the history to that prompt, and the
//! Previous and Next Prompt commands that do the same from the keyboard.

use ensemblr_ui::timeline::rail::{Place, Rail, Step};
use gpui::{AppContext as _, Context, Entity, Window};
use gpui_component::message_scroller::MessageScrollerState;

use crate::model::rows::rail_prompts;
use crate::ui::task_view::TaskView;

/// A rail that scrolls `rows` to the prompt it jumps to.
pub(super) fn new(
    rows: &Entity<MessageScrollerState>,
    cx: &mut Context<'_, TaskView>,
) -> Entity<Rail> {
    let rows = rows.downgrade();
    cx.new(|_| {
        Rail::new(move |place, _, cx| {
            // The history holds every prompt: each is a row.
            let Place::Row(row) = place else {
                return;
            };
            // The history is gone only with its view.
            let _gone = rows.update(cx, |rows, cx| rows.scroll_to_item(row, cx));
        })
    })
}

impl TaskView {
    /// The rail beside the history.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn rail(&self) -> &Entity<Rail> {
        &self.rail
    }

    /// Ticks the prompts among the rows as last laid out.
    pub(super) fn tick_prompts(&self, cx: &mut Context<'_, Self>) {
        let prompts = rail_prompts(self.history.rows(), self.model.read(cx).timeline());
        self.rail
            .update(cx, |rail, cx| rail.set_prompts(prompts, cx));
    }

    /// Scrolls the history to the prompt before the one at its top, or the
    /// one after.
    pub(crate) fn jump_prompt(&self, step: Step, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.rail.update(cx, |rail, cx| {
            rail.jump(step, window, cx);
        });
    }
}
