//! The virtualized timeline (phase 8, Builder A; the plan's §3.3): a GPUI
//! `list` over [`SessionTimeline`]'s rows, bottom aligned, ≤ 720 wide and
//! centred (`model::layout::TIMELINE_MAX`), each row drawn by Builder B's
//! [`row::row`]; scrolling near the top asks for the next older page;
//! Jump to latest, with the count of new entries, shows while the user is
//! scrolled up. Keys in the `Timeline` context: `PgUp`, `PgDn`, Home, End. The
//! list's root is an accessibility `Log`.
//!
//! `row` and `empty` are Builder B's; the rest of this directory is
//! Builder A's.
//!
//! The view takes no keyboard of its own (`docs/gpui.md` §Text selection):
//! a click into a message gives that message the keyboard, and the keys
//! here work from there. End is the Jump to latest command's chord; `PgUp`,
//! `PgDn` and Home scroll, as a text view's keys do, and aren't commands.

pub(crate) mod empty;
pub(crate) mod row;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window, div, list, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, IconName};

use crate::command::chat::{ChatTabCommand, TIMELINE_CONTEXT};
use crate::command::{self, CommandId};
use crate::model::chat::timeline::Row;
use crate::model::layout::TIMELINE_MAX;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings;

/// The timeline column's padding each side (DL §3.1).
const PADDING: f32 = 24.;

/// How far above the timeline's bottom Jump to latest sits.
const JUMP_INSET: f32 = 12.;

/// What draws a row: Builder B's [`row::row`], or a test's.
type RowFn = fn(&Row, &Entity<SessionTimeline>, &mut Window, &mut App) -> AnyElement;

/// One on-screen tab's timeline.
pub(crate) struct TimelineView {
    timeline: Entity<SessionTimeline>,
    render_row: RowFn,
    _changed: Subscription,
}

impl TimelineView {
    /// The view of `timeline`.
    pub(crate) fn new(timeline: Entity<SessionTimeline>, cx: &mut Context<'_, Self>) -> Self {
        let changed = cx.observe(&timeline, |_, _, cx| cx.notify());
        Self {
            timeline,
            render_row: row::row,
            _changed: changed,
        }
    }

    /// The view drawing each row with `render_row`, for the tests that
    /// need rows of a known height.
    #[cfg(test)]
    pub(crate) fn drawing_rows_with(mut self, render_row: RowFn) -> Self {
        self.render_row = render_row;
        self
    }

    /// The timeline it shows.
    pub(crate) const fn timeline(&self) -> &Entity<SessionTimeline> {
        &self.timeline
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<'_, Self>) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let timeline = &self.timeline;
        match keystroke.key.as_str() {
            "pageup" => timeline.update(cx, |timeline, cx| timeline.scroll_pages(-1., cx)),
            "pagedown" => timeline.update(cx, |timeline, cx| timeline.scroll_pages(1., cx)),
            "home" => timeline.update(cx, SessionTimeline::scroll_to_top),
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Render for TimelineView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let timeline = self.timeline.clone();
        let render_row = self.render_row;
        let (state, following, unseen) = {
            let shown = self.timeline.read(cx);
            (shown.list().clone(), shown.following(), shown.unseen())
        };
        let rows = list(state, move |index, window, cx| {
            let row = timeline.read(cx).rows().get(index).cloned();
            let content = row.map_or_else(
                || gpui::Empty.into_any_element(),
                |row| render_row(&row, &timeline, window, cx),
            );
            div()
                .w_full()
                .flex()
                .justify_center()
                .px(px(PADDING))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .max_w(px(TIMELINE_MAX))
                        .child(content),
                )
                .into_any_element()
        })
        .size_full();
        div()
            .id("timeline")
            .key_context(TIMELINE_CONTEXT)
            .role(Role::Log)
            .relative()
            .size_full()
            .min_h_0()
            .on_key_down(cx.listener(Self::key_down))
            .child(rows)
            .when(!following, |this| this.child(jump(unseen, cx)))
    }
}

/// Jump to latest, bottom centre over the timeline, with how many entries
/// came since the view stopped following.
fn jump(unseen: u32, cx: &App) -> impl IntoElement {
    let command = CommandId::ChatTab(ChatTabCommand::JumpToLatest);
    // Full height, not small: a target that floats over moving text.
    let button = Button::new("jump-to-latest")
        .outline()
        .icon(IconName::ArrowDown)
        .tooltip(strings::chat::label(ChatTabCommand::JumpToLatest))
        .rounded_full()
        .bg(cx.theme().background)
        .when(unseen > 0, |button| button.label(unseen.to_string()))
        .on_click(move |_, window, cx| window.dispatch_action(command::action(command), cx));
    div()
        .absolute()
        .bottom(px(JUMP_INSET))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(button)
}

#[cfg(test)]
mod tests;
