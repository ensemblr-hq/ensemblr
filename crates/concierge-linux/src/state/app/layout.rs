//! How [`AppState`] lays out the Main window: the sidebar and each Task's
//! Outputs panel, shown or hidden, and each Project collapsed or expanded,
//! kept in the layout file between runs.

use std::sync::Arc;

use concierge_core::{ProjectId, TaskId};
use gpui::{AppContext as _, Context};

use super::AppState;
use crate::layout::{Layout, LayoutFile};

impl AppState {
    /// Lays the Main window out as `file` says, and keeps every change there
    /// from now on. A file the UI can't read leaves the default layout, and
    /// the next change writes over it.
    pub(crate) fn restore_layout(&mut self, file: LayoutFile, cx: &mut Context<'_, Self>) {
        match file.load() {
            Ok(layout) => self.layout = layout,
            Err(error) => tracing::warn!(
                path = %file.path().display(),
                %error,
                "couldn't read the Main window's layout; starting with everything shown"
            ),
        }
        self.layout_file = Some(Arc::new(file));
        cx.notify();
    }

    /// How the Main window is laid out.
    pub(crate) const fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Shows the sidebar if it is hidden, and hides it if it is shown.
    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<'_, Self>) {
        self.change_layout(self.layout.toggle_sidebar(), cx);
    }

    /// Shows `task`'s Outputs panel if it is hidden, and hides it if it is
    /// shown.
    pub(crate) fn toggle_outputs(&mut self, task: TaskId, cx: &mut Context<'_, Self>) {
        self.change_layout(self.layout.toggle_outputs(task), cx);
    }

    /// Expands `project` in the sidebar if it is collapsed, and collapses it
    /// if it is expanded.
    pub(crate) fn toggle_project(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        self.change_layout(self.layout.toggle_project(project), cx);
    }

    /// Takes `layout` and writes it to the layout file, off the UI thread.
    fn change_layout(&mut self, layout: Layout, cx: &mut Context<'_, Self>) {
        self.layout = layout;
        cx.notify();
        let Some(file) = self.layout_file.clone() else {
            return;
        };
        self.layout_changes += 1;
        let change = self.layout_changes;
        let layout = self.layout.clone();
        cx.background_spawn(async move {
            if let Err(error) = file.save(change, &layout) {
                tracing::warn!(
                    path = %file.path().display(),
                    %error,
                    "couldn't save the Main window's layout"
                );
            }
        })
        .detach();
    }
}
