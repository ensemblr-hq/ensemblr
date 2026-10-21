//! The Task view's side of the Outputs panel (`ui::outputs`): its rows,
//! kept in step with the Task's files as the history changes, so drawing a
//! frame reads them rather than going through the whole history again.

use std::mem;

use gpui::{App, Context, IntoElement, div};

use crate::model::outputs::OutputList;
use crate::ui::outputs::{outputs_panel, panel_row};
use crate::ui::task_view::TaskView;

impl TaskView {
    /// Lists `list` in the Outputs panel.
    pub(super) fn list_outputs(&mut self, list: OutputList) {
        self.panel_rows = list.rows(self.work_files_open);
        self.outputs = list;
    }

    /// Opens the Outputs panel's Work files, or folds them again.
    pub(crate) fn toggle_work_files(&mut self, cx: &mut Context<'_, Self>) {
        self.work_files_open = !self.work_files_open;
        let list = mem::take(&mut self.outputs);
        self.list_outputs(list);
        cx.notify();
    }

    /// The Outputs panel.
    pub(super) fn outputs_panel(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let row = move |index: usize, cx: &mut App| {
            let cx: &App = cx;
            let Some(entity) = view.upgrade() else {
                return div().into_any_element();
            };
            let this = entity.read(cx);
            let Some(&row) = this.panel_rows.get(index) else {
                return div().into_any_element();
            };
            let (app, harness) = (this.model.read(cx).app(), this.model.read(cx).harness());
            panel_row(
                row,
                &this.outputs,
                this.work_files_open,
                view.clone(),
                app,
                harness,
                cx,
            )
        };
        outputs_panel(
            self.outputs.outputs.len(),
            &self.panel_rows,
            &self.panel_scroll,
            row,
            cx,
        )
    }
}
