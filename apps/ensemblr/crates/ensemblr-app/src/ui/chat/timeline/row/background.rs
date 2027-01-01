//! A background task's Started row in the timeline (phase 22): one quiet line,
//! the kind's icon, what started and the task's name. How it ended is the
//! shared timeline's (`ensemblr_ui::timeline::BackgroundEnd`), and this row's
//! icon and words stand where that one's and a tool call's do.

use ensemblr_core::harness_activity::BackgroundKind;
use ensemblr_ui::commands::one_line;
use ensemblr_ui::icon_size;
use ensemblr_ui::space;
use ensemblr_ui::theme::hover_fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex};

use crate::model::chat::activity::kind_icon;
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;

/// The row of the task `id`, of `kind` and called `description`, as it
/// started. Its Harness id is its tip. While its `run` still goes on, the row
/// is a button that opens the background popover on it.
pub(crate) fn started(
    (id, run): (&str, Option<&str>),
    kind: &BackgroundKind,
    description: &str,
    timeline: &Entity<SessionTimeline>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let run = run
        .filter(|run| {
            let held = timeline.read(cx);
            held.activity()
                .background
                .iter()
                .any(|view| view.task.id == id && view.run == *run)
        })
        .map(str::to_owned);
    let task = id.to_owned();
    let timeline = timeline.clone();
    let hover = hover_fill(cx);
    h_flex()
        .id(ElementId::from(SharedString::from(format!(
            "background-{id}"
        ))))
        .debug_selector({
            let id = id.to_owned();
            move || format!("background-started-{id}")
        })
        .h(px(space::rows::DENSE))
        .mx(px(-space::INLINE))
        .px(px(space::INLINE))
        .gap_2()
        .rounded_lg()
        .text_body()
        .text_color(muted)
        .when_some(run, |row, run| {
            row.cursor_pointer()
                .hover(move |row| row.bg(hover))
                .on_click(move |_, _, cx| {
                    timeline.update(cx, |timeline, cx| {
                        timeline.set_activity_popover(Some(ActivityPopover::Background), cx);
                        timeline.select_background_run(&task, &run, cx);
                        timeline.show_background_output(true, cx);
                    });
                })
        })
        .tip(SharedString::from(words::task_tip(id)))
        .child(
            Icon::default()
                .path(kind_icon(kind))
                .size(px(icon_size::INLINE))
                .flex_none()
                .text_color(muted),
        )
        .child(div().flex_none().child(words::background_started(kind)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_small()
                .child(one_line(description)),
        )
        .into_any_element()
}
