//! The background popover: the task list, with the keyboard of design
//! language §4.3, over the detail of the selected task (`detail`). The
//! popover opens upward from the strip and reaches no higher than the chat
//! tabs: [`plan`] shares that height between the list and the output.

use ensemblr_client::{BackgroundStatus, BackgroundTaskView};
use ensemblr_ui::icon_size;
use ensemblr_ui::status_mark::{self, Shape, Tone as MarkTone};
use ensemblr_ui::theme::{hover_fill, selected_fill};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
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
    let tail = ui.output.as_ref().map_or("", |output| output.text.as_str());
    let reserved = tasks.iter().any(|view| view.task.has_output);
    let wanted = detail::wanted_lines(chosen, ui.output_shown, tail);
    let stop_noted =
        chosen.is_some_and(|view| stop_note(view, ui.stops.get(&view.task.id)).is_some());
    let planned = |banner: bool| plan::Plan {
        reserved,
        ..plan::plan(
            room,
            tasks.len(),
            notes_height(banner, stop_noted),
            chosen.is_some_and(|view| detail::command_of(view).is_some()),
            if reserved {
                wanted.max(plan::LINES_FLOOR)
            } else {
                wanted
            },
        )
    };
    let with_banner = planned(activity.stale);
    let banner_gives_way = activity.stale && with_banner.lines < wanted.min(plan::STALE_LINES);
    let plan = if banner_gives_way {
        plan::Plan {
            lines: plan::lines_in(notes_height(true, false), with_banner.lines).min(wanted),
            ..with_banner
        }
    } else {
        with_banner
    };
    scroll_to_selected(handles, selected, chosen_id, plan.list);
    let keys = keys_for(chosen, activity, ui);
    v_flex()
        .w(px(BACKGROUND_WIDTH))
        .max_h(px(room))
        .gap_2()
        .child(header(tasks.len(), keys, cx))
        .when(activity.stale && !banner_gives_way, |column| {
            column.child(banner(cx))
        })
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

/// Brings the selected row whole into view once per selection and per
/// height of the list: where it was chosen by a click, or kept from an
/// earlier opening. The height is part of the key because the first draw
/// of a popover may be taller than the one the window settles on, and an
/// offset worked out for the taller list leaves the row below the shorter
/// one. Rows have one height, so the offset is worked out, not measured.
/// The keys scroll as they move.
fn scroll_to_selected(
    handles: &Handles,
    selected: Option<usize>,
    id: Option<&str>,
    list_height: f32,
) {
    let mut scrolled = handles.scrolled.borrow_mut();
    match (selected, id) {
        (Some(at), Some(id)) => {
            let seen = (id.to_owned(), list_rows(list_height));
            if scrolled.as_ref() != Some(&seen) {
                let top = scroll_top(at, list_height);
                handles
                    .list_scroll
                    .set_offset(gpui::point(px(0.), px(-top)));
                *scrolled = Some(seen);
            }
        }
        (None, None) => *scrolled = None,
        _ => {}
    }
}

/// How far down the list scrolls so the row at `at` ends at the bottom of
/// a view `list_height` px tall (or the list starts at its top, when the
/// row is within the first view).
fn scroll_top(at: usize, list_height: f32) -> f32 {
    let foot = rows_f32(at + 1) * ROW;
    (foot - list_height).max(0.)
}

/// How many whole rows a list `height` px tall shows.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a handful of rows from a non-negative height"
)]
fn list_rows(height: f32) -> u32 {
    (height / ROW).round().max(0.) as u32
}

/// The keys the list answers for the selected task: ↑ ↓ and Esc always,
/// ↵ where the task has an output to show, ⌫ where Stop is on.
fn keys_for(
    chosen: Option<&BackgroundTaskView>,
    activity: &crate::model::chat::activity::Activity,
    ui: &crate::model::chat::activity::ActivityUi,
) -> String {
    let Some(view) = chosen else {
        return words::keys_hint(true, true);
    };
    let output = view.task.has_output && activity.capabilities.read_output;
    let stop = stop_control(
        view,
        activity.capabilities,
        ui.stops.get(&view.task.id),
        activity.stale,
    ) == StopControl::Available;
    words::keys_hint(output, stop)
}

/// The title and the keys beside it: the title leads, the keys are meta.
fn header(count: usize, keys: String, cx: &App) -> impl IntoElement {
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
                .child(keys),
        )
}

/// The lost-contact banner over the list: a neutral block with a clock,
/// never a warning hue (design language §2.3). One line, so it leaves the
/// output its lines at the minimum window; the tooltip says the rest.
fn banner(cx: &App) -> impl IntoElement {
    h_flex()
        .id("activity-stale-banner")
        .items_center()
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
                .flex_none(),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .child(words::STALE_BANNER_SHORT),
        )
        .tip(Tip::new(words::STALE_BANNER))
}

/// What the list keeps for its scrollbar, in px, while it scrolls: the
/// bar has a gutter of its own, so it never covers a row's age or state.
const SCROLLBAR_GUTTER: f32 = 12.;

/// The scrolling list, which takes the focus when the popover opens and
/// answers ↑ ↓ ↵ ⌫. Its bar is always shown, in a gutter of its own while
/// there are more rows than the view holds. There is no fade over the last
/// row: it would wash out the selected row's state.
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
    let scrolls = ROW * rows_f32(tasks.len()) > height + 1.;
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
                .when(scrolls, |list| list.pr(px(SCROLLBAR_GUTTER)))
                .track_scroll(&handles.list_scroll)
                .children(tasks.iter().enumerate().map(|(at, view)| {
                    row(handles, at, view, (selected == Some(at), stale), now, cx)
                })),
        )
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
    let run = view.run.clone();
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
                timeline.select_background_run(&id, &run, cx);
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

/// A task's state: a mark and a word in secondary ink, so the list reads at
/// a glance and every state wears the same treatment, never a pill. The
/// synced working mark turns for Running and for Stopping…; Paused has the
/// pause glyph; after contact was lost every mark is still, a clock, and
/// the word says what was last seen.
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
        return h_flex()
            .flex_none()
            .gap_1()
            .child(status_mark::glyph(Shape::Working, status_mark::SIZE, muted))
            .child(word(words::state(BackgroundStatus::Stopping)))
            .into_any_element();
    }
    match status {
        BackgroundStatus::Paused => super::trigger::glyph_words(
            Icon::default().path("icons/pause.svg"),
            words::state(status),
            muted,
        ),
        _ => h_flex()
            .flex_none()
            .gap_1()
            .child(status_mark::mark(Shape::Working, MarkTone::Ink, cx))
            .child(word(words::state(status)))
            .into_any_element(),
    }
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
        timeline.stop_selected_background(&id, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selected_row_scrolls_to_end_at_the_bottom_of_the_view() {
        assert_eq!(scroll_top(0, 2. * ROW), 0.);
        assert_eq!(scroll_top(1, 2. * ROW), 0.);
        assert_eq!(scroll_top(4, 2. * ROW), 3. * ROW);
        assert_eq!(scroll_top(6, 5. * ROW), 2. * ROW);
    }

    #[test]
    fn a_taller_first_draw_does_not_keep_the_row_out_of_a_shorter_list() {
        assert_ne!(
            list_rows(5. * ROW),
            list_rows(2. * ROW),
            "the offset is worked out again when the list's height changes"
        );
        assert_eq!(list_rows(2. * ROW), list_rows(2. * ROW + 0.4));
    }
}
