//! The agent's task list, as it last wrote it in the turn: one line,
//! "Tasks · 3 of 7 done", open while its turn runs, each task with its
//! mark; once the turn ended it folds to the line and opens on a click.

use ensemblr_core::timeline::{EntryKind, TaskItem, TaskStatus};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::frame::{self, Drawn};
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;

/// A task's row.
const TASK: f32 = 24.;

/// The row of a turn's task list: `items` as first written, the turn's
/// later lists among the followers.
pub(super) fn list(
    entry: &EntryRow,
    items: &[TaskItem],
    timeline: &Entity<SessionTimeline>,
    cx: &App,
) -> AnyElement {
    let seq = entry.entry.seq;
    let read = timeline.read(cx);
    let items = entry
        .followers
        .iter()
        .rev()
        .find_map(|follower| match &follower.kind {
            EntryKind::TaskList { items } => Some(items.as_slice()),
            _ => None,
        })
        .unwrap_or(items);
    let running = frame::running_turn(read) == Some(entry.entry.turn);
    let open = running || frame::toggled(read, seq);
    let done = items
        .iter()
        .filter(|item| item.status == TaskStatus::Completed)
        .count();
    let line = frame::line(("tasks", seq.0), cx)
        .child(frame::icon(Drawn::ListChecks, cx))
        .child(frame::strong(words::TASKS, cx))
        .child(frame::figure(words::tasks_done(done, items.len()), cx).flex_1())
        .when(!running, |line| line.child(frame::chevron(open, cx)));
    let line = if running {
        line
    } else {
        frame::toggles(line, timeline, seq, cx)
    };
    if !open {
        return line.into_any_element();
    }
    v_flex()
        .w_full()
        .child(line)
        .children(items.iter().map(|item| task(item, cx)))
        .into_any_element()
}

/// One task: its mark and its words, the active form while under way.
fn task(item: &TaskItem, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (mark, words, color, weight) = match item.status {
        TaskStatus::Pending => (
            frame::pending_mark(cx),
            item.content.clone(),
            theme.foreground,
            FontWeight::NORMAL,
        ),
        TaskStatus::InProgress => (
            frame::working(cx),
            if item.active_form.is_empty() {
                item.content.clone()
            } else {
                item.active_form.clone()
            },
            theme.foreground,
            FontWeight::MEDIUM,
        ),
        TaskStatus::Completed => (
            frame::done_mark(cx),
            item.content.clone(),
            theme.muted_foreground,
            FontWeight::NORMAL,
        ),
    };
    h_flex()
        .h(px(TASK))
        .gap_2()
        .pl(px(frame::LINE_PAD + 1.))
        .text_sm()
        .child(
            div()
                .flex_none()
                .w(px(frame::ICON))
                .flex()
                .justify_center()
                .child(mark),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(color)
                .font_weight(weight)
                .child(words),
        )
}
