//! The background popover: the task list, with the keyboard of design
//! language §4.3, over the detail of the selected task (`detail`).

use ensemblr_client::{BackgroundStatus, BackgroundTaskView};
use ensemblr_ui::icon_size;
use ensemblr_ui::theme::{hover_fill, selected_fill};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::format::{
    Step, StopControl, elapsed_since, kind_icon, position, stepped, stop_control, task_line,
    task_title,
};
use super::{BACKGROUND_WIDTH, Handles, detail};
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::activity as words;

/// A task's row: two lines, as tall as the lists of the app's two-line
/// rows.
const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// Rows the list shows before it scrolls.
const LIST_ROWS: usize = 4;

/// What the window leaves the popover of its height: the title bar, the
/// composer under the strip and a margin.
const WINDOW_RESERVE: f32 = 180.;

/// How tall the popover may be, from the window's height.
fn room(window: &Window) -> f32 {
    (f32::from(window.viewport_size().height) - WINDOW_RESERVE).clamp(260., 560.)
}

/// The popover's body: the title, the list and the selected task's detail.
pub(super) fn panel(handles: &Handles, window: &Window, cx: &App) -> AnyElement {
    let held = handles.timeline.read(cx);
    let activity = held.activity();
    let ui = held.activity_ui();
    let tasks = &activity.background;
    let now = ensemblr_ui::clock::now_ms(cx);
    let room = room(window);
    let list_height = f32::from(u8::try_from(tasks.len().min(LIST_ROWS)).unwrap_or_default()) * ROW;
    let selected = position(tasks, ui.selected.as_deref());
    let chosen_id = ui.selected.as_deref();
    scroll_to_selected(handles, selected, chosen_id, list_height);
    if let Some(live) = selected.and_then(|at| tasks.get(at)) {
        *handles.last.borrow_mut() = Some(live.clone());
    }
    let gone = match (selected, ui.output_shown) {
        (None, true) => handles
            .last
            .borrow()
            .clone()
            .filter(|view| Some(view.task.id.as_str()) == chosen_id),
        _ => None,
    };
    let chosen = selected.and_then(|at| tasks.get(at)).or(gone.as_ref());
    v_flex()
        .w(px(BACKGROUND_WIDTH))
        .max_h(px(room))
        .gap_2()
        .child(header(tasks.len(), activity.stale, cx))
        .child(list(handles, tasks, selected, now, list_height, cx))
        .child(match chosen {
            Some(view) => detail::detail(
                handles,
                view,
                room - list_height,
                (now, selected.is_none()),
                cx,
            ),
            None => div()
                .px_2()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::SELECT_A_TASK)
                .into_any_element(),
        })
        .into_any_element()
}

/// Brings the selected row into view once per selection: where it was
/// chosen by a click, or kept from an earlier opening. Rows have one
/// height, so the offset is worked out, not measured. The keys scroll as
/// they move.
fn scroll_to_selected(
    handles: &Handles,
    selected: Option<usize>,
    id: Option<&str>,
    list_height: f32,
) {
    let mut scrolled = handles.scrolled.borrow_mut();
    match (selected, id) {
        (Some(at), Some(id)) if scrolled.as_deref() != Some(id) => {
            let foot = f32::from(u16::try_from(at + 1).unwrap_or(u16::MAX)) * ROW;
            let top = (foot - list_height).max(0.);
            handles
                .list_scroll
                .set_offset(gpui::point(px(0.), px(-top)));
            *scrolled = Some(id.to_owned());
        }
        (None, None) => *scrolled = None,
        _ => {}
    }
}

/// The title and the keys under it.
fn header(count: usize, stale: bool, cx: &App) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .items_baseline()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(format!("{} · {count}", words::BACKGROUND)),
                )
                .child(
                    div()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::KEYS_HINT),
                ),
        )
        .when(stale, |column| {
            column.child(
                div()
                    .text_small()
                    .text_color(cx.theme().warning)
                    .child(words::STALE_TIP),
            )
        })
}

/// The scrolling list, which takes the focus when the popover opens and
/// answers ↑ ↓ ↵ ⌫.
fn list(
    handles: &Handles,
    tasks: &[BackgroundTaskView],
    selected: Option<usize>,
    now: u64,
    height: f32,
    cx: &App,
) -> impl IntoElement {
    let on_key = {
        let handles = handles.clone();
        move |event: &KeyDownEvent, _: &mut Window, cx: &mut App| {
            if keyed(&handles, event.keystroke.key.as_str(), cx) {
                cx.stop_propagation();
            }
        }
    };
    div()
        .id("activity-list")
        .track_focus(&handles.list_focus)
        .key_context("ActivityList")
        .on_key_down(on_key)
        .flex_none()
        .max_h(px(height))
        .overflow_y_scroll()
        .track_scroll(&handles.list_scroll)
        .children(
            tasks
                .iter()
                .enumerate()
                .map(|(at, view)| row(handles, at, view, selected == Some(at), now, cx)),
        )
}

/// One task's row: its kind, title and age on the first line, what it is
/// doing and its state on the second. A click selects it and shows its
/// output.
fn row(
    handles: &Handles,
    at: usize,
    view: &BackgroundTaskView,
    selected: bool,
    now: u64,
    cx: &App,
) -> impl IntoElement {
    let task = &view.task;
    let muted = cx.theme().muted_foreground;
    let hover = hover_fill(cx);
    let id = task.id.clone();
    let timeline = handles.timeline.clone();
    let request = handles.timeline.read(cx).activity_ui().stops.get(&task.id);
    let stopping = matches!(
        stop_control(
            view,
            handles.timeline.read(cx).activity().capabilities,
            request,
            handles.timeline.read(cx).activity().stale,
        ),
        StopControl::Stopping
    );
    let state = if stopping {
        words::state(BackgroundStatus::Stopping)
    } else {
        words::state(task.status)
    };
    div()
        .id(ElementId::from(("activity-task", at)))
        .h(px(ROW))
        .w_full()
        .flex()
        .flex_col()
        .justify_center()
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .when(selected, |row| row.bg(selected_fill(cx)))
        .when(!selected, |row| row.hover(move |row| row.bg(hover)))
        .on_click(move |_, _, cx| {
            timeline.update(cx, |timeline, cx| {
                timeline.select_background(&id, cx);
                timeline.show_background_output(true, cx);
            });
        })
        .child(
            h_flex()
                .gap_2()
                .child(
                    Icon::default()
                        .path(kind_icon(&task.kind))
                        .size(px(icon_size::INLINE))
                        .text_color(muted),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_body()
                        .text_color(cx.theme().foreground)
                        .child(task_title(task)),
                )
                .when_some(elapsed_since(task.started_at, now), |line, elapsed| {
                    line.child(
                        div()
                            .flex_none()
                            .text_small()
                            .text_color(muted)
                            .child(elapsed),
                    )
                }),
        )
        .child(
            h_flex()
                .gap_2()
                .pl(px(icon_size::INLINE + 8.))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_small()
                        .text_color(muted)
                        .child(task_line(task).unwrap_or_default()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_small()
                        .text_color(if stopping { cx.theme().warning } else { muted })
                        .child(state),
                ),
        )
}

/// Handles a key in the list: ↑ and ↓ move the selection, ↵ shows the
/// selected task's output, ⌫ stops it. Whether it was one of those.
fn keyed(handles: &Handles, key: &str, cx: &mut App) -> bool {
    let step = match key {
        "up" => Some(Step::Up),
        "down" => Some(Step::Down),
        _ => None,
    };
    let timeline = handles.timeline.clone();
    if let Some(step) = step {
        let moved = timeline.update(cx, |timeline, cx| {
            let tasks = &timeline.activity().background;
            let current = position(tasks, timeline.activity_ui().selected.as_deref());
            let next = stepped(current, tasks.len(), step)?;
            let id = tasks.get(next)?.task.id.clone();
            timeline.select_background(&id, cx);
            Some(next)
        });
        if let Some(next) = moved {
            handles.list_scroll.scroll_to_item(next);
        }
        return true;
    }
    match key {
        "enter" => {
            timeline.update(cx, |timeline, cx| ensure_selected(timeline, cx, true));
            true
        }
        "backspace" | "delete" => {
            timeline.update(cx, stop_selected);
            true
        }
        _ => false,
    }
}

/// Selects the first task when none is, then shows (or hides) the output.
fn ensure_selected(
    timeline: &mut SessionTimeline,
    cx: &mut gpui::Context<'_, SessionTimeline>,
    show: bool,
) {
    if timeline.activity_ui().selected.is_none()
        && let Some(first) = timeline
            .activity()
            .background
            .first()
            .map(|view| view.task.id.clone())
    {
        timeline.select_background(&first, cx);
    }
    timeline.show_background_output(show, cx);
}

/// Stops the selected task, when its Stop is on.
fn stop_selected(timeline: &mut SessionTimeline, cx: &mut gpui::Context<'_, SessionTimeline>) {
    let Some(id) = timeline.activity_ui().selected.clone() else {
        return;
    };
    let capabilities = timeline.activity().capabilities;
    let on = timeline
        .activity()
        .background
        .iter()
        .find(|view| view.task.id == id)
        .is_some_and(|view| {
            stop_control(
                view,
                capabilities,
                timeline.activity_ui().stops.get(&id),
                timeline.activity().stale,
            ) == StopControl::Available
        });
    if on {
        timeline.stop_background(&id, cx);
    }
}
