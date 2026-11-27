//! The background popover: the task list, with the keyboard of design
//! language §4.3, over the detail of the selected task (`detail`). The
//! popover opens upward from the strip and reaches no higher than the chat
//! tabs: [`plan`] shares that height between the list and the output.

use ensemblr_client::{BackgroundStatus, BackgroundTaskView};
use ensemblr_ui::icon_size;
use ensemblr_ui::status_mark::{self, Shape, Tone as MarkTone};
use ensemblr_ui::theme::{hover_fill, selected_fill};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::base::ScrollbarMode;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::scroll::Scrollbar;
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::format::{
    Step, StopControl, elapsed_since, kind_icon, notes_height, position, stepped, stop_control,
    stop_note, task_line, task_title,
};
use super::plan::{self, ROW};
use super::{BACKGROUND_WIDTH, Handles, detail};
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::activity as words;

/// The popover's body: the title, the list and the selected task's detail.
pub(super) fn panel(handles: &Handles, window: &Window, cx: &App) -> AnyElement {
    let held = handles.timeline.read(cx);
    let activity = held.activity();
    let ui = held.activity_ui();
    let tasks = &activity.background;
    let now = ensemblr_ui::clock::now_ms(cx);
    let room = handles.room(window);
    let selected = position(tasks, ui.selected.as_deref());
    let chosen_id = ui.selected.as_deref();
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
    let notes = notes_height(
        activity.stale,
        chosen.is_some_and(|view| stop_note(view, ui.stops.get(&view.task.id)).is_some()),
        ui.output.as_ref().is_some_and(|output| output.truncated),
    );
    let plan = plan::plan(
        room,
        tasks.len(),
        notes,
        chosen.is_some_and(|view| detail::command_of(view).is_some()),
    );
    scroll_to_selected(handles, selected, chosen_id, plan.list);
    v_flex()
        .w(px(BACKGROUND_WIDTH))
        .max_h(px(room))
        .gap_2()
        .child(header(tasks.len(), cx))
        .when(activity.stale, |column| column.child(banner(cx)))
        .when(!tasks.is_empty(), |column| {
            column.child(list(
                handles,
                tasks,
                (selected, activity.stale),
                (now, plan.list),
                cx,
            ))
        })
        .child(match chosen {
            Some(view) => detail::detail(handles, view, plan, (now, selected.is_none()), cx),
            None => div()
                .px_2()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(if tasks.is_empty() {
                    words::NO_TASKS
                } else {
                    words::SELECT_A_TASK
                })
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

/// The title and the keys beside it: the title leads, the keys are meta.
fn header(count: usize, cx: &App) -> impl IntoElement {
    h_flex()
        .items_baseline()
        .justify_between()
        .gap_3()
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().foreground)
                .child(format!("{} · {count}", words::BACKGROUND)),
        )
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::KEYS_HINT),
        )
}

/// The lost-contact banner over the list: a neutral block with a clock,
/// never a warning hue (design language §2.3).
fn banner(cx: &App) -> impl IntoElement {
    h_flex()
        .items_start()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(cx.theme().foreground.opacity(0.06))
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(
            Icon::default()
                .path("icons/clock.svg")
                .size(px(icon_size::META))
                .mt_1(),
        )
        .child(div().min_w_0().flex_1().child(words::STALE_BANNER))
}

/// The scrolling list, which takes the focus when the popover opens and
/// answers ↑ ↓ ↵ ⌫. Its bar is always shown, and a fade says there are
/// rows under the last one in view.
fn list(
    handles: &Handles,
    tasks: &[BackgroundTaskView],
    (selected, stale): (Option<usize>, bool),
    (now, height): (u64, f32),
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
    let more = tasks.len() > plan::LIST_ROWS
        && handles.list_scroll.offset().y.abs() + px(height) + px(1.)
            < px(ROW * rows_f32(tasks.len()));
    div()
        .relative()
        .flex_none()
        .h(px(height))
        .child(
            div()
                .id("activity-list")
                .track_focus(&handles.list_focus)
                .key_context("ActivityList")
                .on_key_down(on_key)
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&handles.list_scroll)
                .children(tasks.iter().enumerate().map(|(at, view)| {
                    row(handles, at, view, (selected == Some(at), stale), now, cx)
                })),
        )
        .when(more, |list| {
            list.child(
                ensemblr_ui::chrome::fade_into(cx.theme().popover)
                    .bottom_0()
                    .into_any_element(),
            )
        })
        .child(
            div().absolute().inset_0().child(
                Scrollbar::vertical(&handles.list_scroll)
                    .viewport_from_layout()
                    .mode(ScrollbarMode::Always),
            ),
        )
}

/// `rows` as an `f32`.
#[expect(
    clippy::cast_precision_loss,
    reason = "a count of tasks, far under f32's integers"
)]
const fn rows_f32(rows: usize) -> f32 {
    rows as f32
}

/// One task's row: its kind, title and age on the first line, what it is
/// doing and its state on the second. A click selects it and shows its
/// output.
fn row(
    handles: &Handles,
    at: usize,
    view: &BackgroundTaskView,
    (selected, stale): (bool, bool),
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
            stale,
        ),
        StopControl::Stopping
    );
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
                .child(state_cell(task.status, stopping, stale, cx)),
        )
}

/// A task's state: a mark and a word, so the list reads at a glance. The
/// synced working mark turns for Running and for Stopping… (a neutral
/// pill); Paused has the pause glyph; after contact was lost every mark
/// is still, a clock, and the word says what was last seen.
fn state_cell(status: BackgroundStatus, stopping: bool, stale: bool, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let word = |text: &'static str| div().text_small().text_color(muted).child(text);
    if stale {
        return h_flex()
            .flex_none()
            .gap_1()
            .child(
                Icon::default()
                    .path("icons/clock.svg")
                    .size(px(icon_size::META))
                    .text_color(muted),
            )
            .child(word(words::state_stale(status)))
            .into_any_element();
    }
    if stopping {
        return ensemblr_ui::pill::frame(ensemblr_ui::pill::Tone::Neutral, cx)
            .child(status_mark::glyph(Shape::Working, status_mark::SIZE, muted))
            .child(words::state(BackgroundStatus::Stopping))
            .into_any_element();
    }
    match status {
        BackgroundStatus::Paused => glyph_pill_free("icons/pause.svg", words::state(status), cx),
        _ => h_flex()
            .flex_none()
            .gap_1()
            .child(status_mark::mark(Shape::Working, MarkTone::Ink, cx))
            .child(word(words::state(status)))
            .into_any_element(),
    }
}

/// The paused state: the pause glyph before its word, without a pill.
fn glyph_pill_free(path: &'static str, text: &'static str, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .flex_none()
        .gap_1()
        .child(
            Icon::default()
                .path(path)
                .size(px(icon_size::META))
                .text_color(muted),
        )
        .child(div().text_small().text_color(muted).child(text))
        .into_any_element()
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
