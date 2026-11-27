//! The strip's two triggers and the popovers anchored to them: the goal at
//! the left, the background work at the right.

use ensemblr_client::GoalView;
use ensemblr_ui::icon_size;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tip;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, App, Entity, IntoElement, ParentElement as _,
    StyleRefinement, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, Selectable as _, h_flex};

use super::editor::GoalEditor;
use super::format::goal_usage;
use super::goal::{one_line, status_ink};
use super::{Facts, Handles, background, goal};
use crate::state::chat::activity::ActivityPopover;
use crate::strings::chat::activity as words;

/// The goal's trigger and its popover, which fills the strip's left.
/// `editor` is the form while the popover is in it.
pub(super) fn goal_half(
    handles: &Handles,
    facts: &Facts,
    editor: Option<Entity<GoalEditor>>,
    wide: bool,
    cx: &App,
) -> impl IntoElement {
    let open = matches!(
        facts.popover,
        Some(ActivityPopover::Goal | ActivityPopover::GoalEditor)
    );
    let timeline = handles.timeline.clone();
    let content = handles.clone();
    ensemblr_ui::chrome::overlay(Popover::new("activity-goal-popover"), cx)
        .anchor(Anchor::BottomLeft)
        .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
        .trigger_style(StyleRefinement::default().flex_1().min_w_0())
        .trigger(goal_button(facts, wide, open, cx))
        .open(open)
        .on_open_change(move |open: &bool, _, cx| {
            timeline.update(cx, |timeline, cx| {
                timeline.set_activity_popover(open.then_some(ActivityPopover::Goal), cx);
            });
        })
        .content(move |_, _, cx| match &editor {
            Some(editor) => editor.clone().into_any_element(),
            None => goal::panel(&content, cx),
        })
}

/// The goal's one line: its mark, the objective cut to the room, the
/// status, and the usage when the strip is wide.
fn goal_button(facts: &Facts, wide: bool, open: bool, cx: &App) -> Button {
    let muted = cx.theme().muted_foreground;
    let line = match &facts.goal {
        Some(goal) => goal_line(goal, facts.stale, wide, cx),
        None => h_flex()
            .w_full()
            .gap_2()
            .child(mark(muted))
            .child(div().text_small().text_color(muted).child(words::NO_GOAL))
            .into_any_element(),
    };
    let tip = if facts.stale && facts.goal.is_some() {
        words::GOAL_STALE_TIP
    } else {
        words::GOAL_TIP
    };
    Button::new("activity-goal-trigger")
        .ghost()
        .dense()
        .w_full()
        .selected(open)
        .tip(Tip::new(tip))
        .child(line)
}

/// The goal's mark: the target, in `ink`.
fn mark(ink: gpui::Hsla) -> Icon {
    Icon::default()
        .path("icons/circle-dot.svg")
        .size(px(icon_size::META))
        .text_color(ink)
}

/// The text of a goal's trigger.
fn goal_line(goal: &GoalView, stale: bool, wide: bool, cx: &App) -> gpui::AnyElement {
    let ink = status_ink(&goal.status, cx);
    let muted = cx.theme().muted_foreground;
    let status_ink = if stale { muted } else { ink };
    h_flex()
        .w_full()
        .min_w_0()
        .gap_2()
        .child(mark(status_ink))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(cx.theme().foreground)
                .child(one_line(&goal.objective)),
        )
        .child(
            div()
                .flex_none()
                .text_small()
                .text_color(status_ink)
                .child(format!("· {}", words::goal_status(&goal.status))),
        )
        .children(
            goal_usage(goal)
                .filter(|_| wide)
                .map(|usage| {
                    div()
                        .flex_none()
                        .text_small()
                        .text_color(muted)
                        .child(format!("· {usage}"))
                }),
        )
        .into_any_element()
}

/// The background trigger and its popover, at the strip's right.
pub(super) fn background_half(handles: &Handles, facts: &Facts, cx: &App) -> impl IntoElement {
    let open = facts.popover == Some(ActivityPopover::Background);
    let timeline = handles.timeline.clone();
    let content = handles.clone();
    let muted = cx.theme().muted_foreground;
    let (icon, text, ink, tip) = if facts.stale {
        (
            "icons/clock.svg",
            words::STATUS_UNKNOWN.to_owned(),
            cx.theme().warning,
            words::STALE_TIP.to_owned(),
        )
    } else {
        (
            "icons/list-checks.svg",
            words::running(facts.running),
            muted,
            words::background_tip(facts.running),
        )
    };
    ensemblr_ui::chrome::overlay(Popover::new("activity-background-popover"), cx)
        .anchor(Anchor::BottomRight)
        .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
        .track_focus(&handles.list_focus)
        .trigger(
            Button::new("activity-background-trigger")
                .ghost()
                .dense()
                .selected(open)
                .tip(Tip::new(tip))
                .child(
                    h_flex()
                        .gap_1()
                        .child(
                            Icon::default()
                                .path(icon)
                                .size(px(icon_size::META))
                                .text_color(ink),
                        )
                        .child(div().text_small().text_color(ink).child(text)),
                ),
        )
        .open(open)
        .on_open_change(move |open: &bool, _, cx| {
            timeline.update(cx, |timeline, cx| {
                timeline.set_activity_popover(open.then_some(ActivityPopover::Background), cx);
            });
        })
        .content(move |_, window, cx| background::panel(&content, window, cx))
}
