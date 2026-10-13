//! The Tasks tab: every Task in the Project, the most recently active
//! first, with the marks the sidebar shows, and a switch that lists the
//! archived ones too. A click opens the Task.

use concierge_client::TaskInfo;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::switch::Switch;
use gpui_component::tag::Tag;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};

use super::{ProjectView, clickable};
use crate::model::automations::relative;
use crate::model::projects::screen::{archived_count, project_tasks};
use crate::model::tasks;
use crate::ui::main_window::status_mark;
use crate::ui::parts::{muted, now_ms};
use crate::ui::settings::parts::section;

/// How tall a Task's row is.
const ROW_HEIGHT: f32 = 40.;

/// How wide the column of marks is, so the titles line up.
const MARK_WIDTH: f32 = 14.;

impl ProjectView {
    pub(super) fn tasks_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        let project = self.project(cx);
        let show_archived = self.model.read(cx).shows_archived();
        let archived = archived_count(app.tasks(), project);
        let shown = project_tasks(app.tasks(), project, show_archived);
        let now = now_ms();
        let list = if shown.is_empty() {
            muted("No Tasks in this Project yet. New Task starts one.", cx).into_any_element()
        } else {
            v_flex()
                .gap_0p5()
                .children(
                    shown
                        .into_iter()
                        .enumerate()
                        .map(|(index, task)| self.task_row(index, task, now, cx)),
                )
                .into_any_element()
        };
        let body = v_flex()
            .gap_2()
            .children((archived > 0).then(|| self.archived_switch(show_archived, archived)))
            .child(list);
        section(
            "Tasks",
            Some("Every Task in this Project, the most recently active first."),
            body,
            cx,
        )
        .into_any_element()
    }

    /// The switch that lists the `count` archived Tasks too.
    fn archived_switch(&self, shown: bool, count: usize) -> impl IntoElement {
        let model = self.model.clone();
        h_flex().justify_end().child(
            Switch::new("project-show-archived")
                .small()
                .label(format!("Show archived ({count})"))
                .checked(shown)
                .on_click(move |show, _, cx| {
                    let show = *show;
                    model.update(cx, |model, cx| model.set_show_archived(show, cx));
                }),
        )
    }

    /// One Task: what the sidebar marks it with, its title, whether it is
    /// archived, and when anything last happened in it.
    fn task_row(
        &self,
        index: usize,
        task: &TaskInfo,
        now: u64,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let id = task.id;
        let app = self.app.clone();
        let theme = cx.theme();
        let muted_color = theme.muted_foreground;
        let row = h_flex()
            .id(("project-task", index))
            .h(px(ROW_HEIGHT))
            .gap_3()
            .px_2()
            .rounded_md()
            .child(
                h_flex()
                    .w(px(MARK_WIDTH))
                    .flex_none()
                    .justify_center()
                    .children(status_mark(&task.status, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .when(task.archived, |title| title.text_color(muted_color))
                    .child(tasks::title(task).to_owned()),
            )
            .children(
                task.archived
                    .then(|| Tag::secondary().xsmall().rounded_full().child("Archived")),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(relative(task.last_activity, now)),
            )
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.select(Some(id), cx));
            });
        clickable(row, cx).into_any_element()
    }
}
