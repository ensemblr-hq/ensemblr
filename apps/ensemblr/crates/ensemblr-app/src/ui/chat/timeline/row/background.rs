//! A background task's Started and Ended rows in the timeline (phase 22):
//! one quiet line each, like a Subagent's card but flat: the kind's icon,
//! what happened, and for an end the outcome and what the task reported.

use ensemblr_core::harness_activity::{BackgroundKind, BackgroundOutcome};
use ensemblr_core::timeline::BackgroundPhase;
use ensemblr_ui::icon_size;
use ensemblr_ui::theme::hover_fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex};

use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;

/// The row's height: the dense row of the scale.
const ROW_HEIGHT: f32 = ensemblr_ui::space::rows::DENSE;

/// The icon of a kind of background work.
const fn icon_path(kind: &BackgroundKind) -> &'static str {
    match kind {
        BackgroundKind::Subagent => "icons/bot.svg",
        BackgroundKind::Shell => "icons/terminal.svg",
        BackgroundKind::Monitor => "icons/monitor.svg",
        BackgroundKind::Workflow => "icons/list-tree.svg",
        BackgroundKind::McpTask => "icons/plug.svg",
        BackgroundKind::Other(_) => "icons/activity.svg",
    }
}

/// The row of the task `id`, of `kind`, at `phase`: its icon, the line
/// naming what happened and the task, and an ended task's report after
/// it. A failed end reads in the danger ink; the task's Harness id is its
/// tip. While the task still runs, the row is a button that opens the
/// background popover on it.
pub(crate) fn draw(
    id: &str,
    kind: &BackgroundKind,
    phase: &BackgroundPhase,
    timeline: &Entity<SessionTimeline>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let (text, report, ink) = match phase {
        BackgroundPhase::Started => (
            words::background_started(kind),
            String::new(),
            theme.muted_foreground,
        ),
        BackgroundPhase::Ended { outcome, summary } => (
            words::background_ended(kind, outcome),
            summary.trim().to_owned(),
            if *outcome == BackgroundOutcome::Failed {
                theme.danger
            } else {
                theme.muted_foreground
            },
        ),
    };
    let held = timeline.read(cx);
    let title = held.background_title(id);
    let live = held
        .activity()
        .background
        .iter()
        .any(|view| view.task.id == id);
    let detail = [title, Some(report).filter(|report| !report.is_empty())]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let tip = SharedString::from(format!("Task {id}"));
    let task = id.to_owned();
    let timeline = timeline.clone();
    let hover = hover_fill(cx);
    h_flex()
        .id(ElementId::from(SharedString::from(format!(
            "background-{id}"
        ))))
        .w_full()
        .h(px(ROW_HEIGHT))
        .px_2()
        .gap_2()
        .items_center()
        .rounded_md()
        .text_body()
        .text_color(ink)
        .when(live, |row| {
            row.cursor_pointer()
                .hover(move |row| row.bg(hover))
                .on_click(move |_, _, cx| {
                    timeline.update(cx, |timeline, cx| {
                        timeline.set_activity_popover(Some(ActivityPopover::Background), cx);
                        timeline.select_background(&task, cx);
                        timeline.show_background_output(true, cx);
                    });
                })
        })
        .tip(tip)
        .child(
            Icon::default()
                .path(icon_path(kind))
                .size(px(icon_size::INLINE))
                .text_color(ink),
        )
        .child(div().flex_none().child(SharedString::from(text)))
        .when(!detail.is_empty(), |row| {
            row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(SharedString::from(detail)),
            )
        })
        .into_any_element()
}
