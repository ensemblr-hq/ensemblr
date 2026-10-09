//! The Main window's own title bar: where the user is, and the close button
//! that asks first while the editor holds unsaved edits.

use gpui::{Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px};
use gpui_component::{ActiveTheme as _, TitleBar, h_flex};

use super::MainWindow;
use crate::model::tasks;
use crate::state::app::AppState;
use crate::ui::parts::brand_mark;

impl MainWindow {
    /// The title bar: the brand, then the open Automation or the open
    /// Task's Project and title.
    pub(super) fn title_bar(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let title = self
            .task
            .as_ref()
            .and_then(|view| view.read(cx).model().read(cx).info().cloned());
        let project = title
            .as_ref()
            .and_then(|task| task.project)
            .and_then(|id| self.app.read(cx).projects().get(id))
            .map(|project| project.name.clone());
        let automation = self.automation.as_ref().map(|(_, view)| {
            let draft = view
                .read(cx)
                .model()
                .read(cx)
                .draft()
                .name
                .trim()
                .to_owned();
            if draft.is_empty() {
                "New Automation".to_owned()
            } else {
                draft
            }
        });
        let closing = self.app.clone();
        TitleBar::new()
            .on_close_window(move |_, window, cx| {
                if closing.update(cx, AppState::ask_to_close) {
                    window.remove_window();
                }
            })
            .child(
                h_flex()
                    .gap_2()
                    .px_1()
                    .child(brand_mark(px(14.)))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Concierge"),
                    )
                    .children(automation.map(|name| {
                        h_flex()
                            .gap_2()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child("/")
                            .child(name)
                    }))
                    .children(title.map(|task| {
                        h_flex()
                            .gap_2()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .children(
                                project.map(|project| h_flex().gap_2().child("/").child(project)),
                            )
                            .child("/")
                            .child(tasks::title(&task).to_owned())
                    })),
            )
    }
}
