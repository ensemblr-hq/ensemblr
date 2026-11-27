//! The strip's two triggers and the popovers anchored to them: the goal at
//! the left, the background work at the right. Each is a ghost button with
//! a chevron after its label, a hover fill, and the held fill while its
//! popover is open; the strip itself has no box.

use ensemblr_client::{GoalStatus, GoalView};
use ensemblr_ui::icon_size;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::theme::selected_fill;
use ensemblr_ui::tooltip::Tip;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Entity, Hsla, IntoElement, ParentElement as _, StyleRefinement,
    Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, IconName, Selectable as _, h_flex};

use super::editor::GoalEditor;
use super::format::goal_usage;
use super::goal::{one_line, status_ink};
use super::{Facts, Handles, background, goal};
use crate::state::chat::activity::ActivityPopover;
use crate::strings::chat::activity as words;

/// The goal's trigger and its popover, which takes what the strip leaves
/// of its left. `editor` is the form while the popover is in it.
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
        .trigger_style(StyleRefinement::default().min_w_0())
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

/// A ghost trigger around `line`: dense, with the hover fill, the held
/// fill while `open`, and a chevron after the line.
fn ghost(id: &'static str, open: bool, tip: Tip, line: AnyElement, cx: &App) -> Button {
    Button::new(id)
        .ghost()
        .dense()
        .selected(open)
        .when(open, |button| button.bg(selected_fill(cx)))
        .tip(tip)
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap_1()
                .child(line)
                .child(chevron(cx)),
        )
}

/// The chevron that says the trigger opens upward.
fn chevron(cx: &App) -> Icon {
    Icon::new(IconName::ChevronUp)
        .size(px(icon_size::META))
        .text_color(cx.theme().muted_foreground)
}

/// The goal's one line: its mark, the objective cut to the room, the
/// status, and the usage when the strip is wide; its mark alone while the
/// strip is compact.
fn goal_button(facts: &Facts, wide: bool, open: bool, cx: &App) -> Button {
    let muted = cx.theme().muted_foreground;
    let line = match &facts.goal {
        Some(goal) if facts.compact => {
            let ink = if facts.stale {
                muted
            } else {
                status_ink(&goal.status, cx)
            };
            mark(ink).into_any_element()
        }
        None if facts.compact => mark(muted).into_any_element(),
        Some(goal) => goal_line(goal, facts.stale, wide, cx),
        None => h_flex()
            .gap_2()
            .child(mark(muted))
            .child(
                div()
                    .text_small()
                    .text_color(muted)
                    .child(words::GOAL_TRIGGER),
            )
            .into_any_element(),
    };
    let tip = if facts.stale && facts.goal.is_some() {
        words::GOAL_STALE_TIP
    } else {
        words::GOAL_TIP
    };
    ghost("activity-goal-trigger", open, Tip::new(tip), line, cx)
}

/// The goal's mark: the target, in `ink`.
fn mark(ink: Hsla) -> Icon {
    Icon::default()
        .path("icons/circle-dot.svg")
        .size(px(icon_size::META))
        .text_color(ink)
}

/// The text of a goal's trigger.
fn goal_line(goal: &GoalView, stale: bool, wide: bool, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let ink = if stale {
        muted
    } else {
        status_ink(&goal.status, cx)
    };
    h_flex()
        .w_full()
        .min_w_0()
        .gap_2()
        .child(mark(ink))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(cx.theme().foreground)
                .child(one_line(&goal.objective)),
        )
        .child(status_cell(&goal.status, stale, cx))
        .children(goal_usage(goal).filter(|_| wide).map(|usage| {
            div()
                .flex_none()
                .text_small()
                .text_color(muted)
                .child(format!("· {usage}"))
        }))
        .into_any_element()
}

/// A goal's status in the strip: plain words while it works, and a 12 px
/// mark before its word where it is reached, waits or stopped short, all in
/// secondary ink but the reached check (design language §2.3: no warning
/// hue, and no pill inside the ghost trigger). Plain muted words once
/// contact was lost.
fn status_cell(status: &GoalStatus, stale: bool, cx: &App) -> AnyElement {
    let words = words::goal_status(status);
    let muted = cx.theme().muted_foreground;
    if stale {
        return muted_words(format!("· {words}"), cx);
    }
    match status {
        GoalStatus::Active | GoalStatus::Other(_) => muted_words(format!("· {words}"), cx),
        GoalStatus::Complete => glyph_words(
            Icon::new(IconName::Check),
            words,
            ensemblr_ui::theme::hues(cx).finished_text,
        ),
        GoalStatus::Paused => glyph_words(Icon::default().path("icons/pause.svg"), words, muted),
        GoalStatus::Blocked | GoalStatus::UsageLimited | GoalStatus::BudgetLimited => {
            glyph_words(Icon::default().path("icons/clock.svg"), words, muted)
        }
    }
}

/// Small muted words that keep their size.
fn muted_words(text: String, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

/// A 12 px mark and `text` after it, both in `ink`, with no container: the
/// one treatment of a state in the strip, the list and the goal popover.
pub(super) fn glyph_words(
    icon: Icon,
    text: impl Into<gpui::SharedString>,
    ink: Hsla,
) -> AnyElement {
    h_flex()
        .flex_none()
        .gap_1()
        .text_small()
        .text_color(ink)
        .child(icon.size(px(icon_size::META)).text_color(ink))
        .child(text.into())
        .into_any_element()
}

/// The background trigger and its popover, at the strip's right. It
/// stays while its popover is open with nothing running, so the last
/// task's final output and Copy stay until the user closes it.
pub(super) fn background_half(handles: &Handles, facts: &Facts, cx: &App) -> impl IntoElement {
    let open = facts.popover == Some(ActivityPopover::Background);
    let timeline = handles.timeline.clone();
    let content = handles.clone();
    let muted = cx.theme().muted_foreground;
    let (running, paused) = (facts.running, facts.paused);
    let (line, tip) = if facts.compact {
        let count = if facts.stale {
            None
        } else {
            Some((running + paused).to_string())
        };
        let glyph = if facts.stale {
            "icons/clock.svg"
        } else {
            "icons/list-checks.svg"
        };
        (
            h_flex()
                .gap_1()
                .text_small()
                .text_color(muted)
                .child(
                    Icon::default()
                        .path(glyph)
                        .size(px(icon_size::META))
                        .text_color(muted),
                )
                .children(count)
                .into_any_element(),
            if facts.stale {
                words::STALE_TIP.to_owned()
            } else {
                words::background_tip(running, paused)
            },
        )
    } else if facts.stale {
        (
            glyph_words(
                Icon::default().path("icons/clock.svg"),
                words::STATUS_UNKNOWN,
                muted,
            ),
            words::STALE_TIP.to_owned(),
        )
    } else {
        (
            h_flex()
                .gap_1()
                .child(
                    Icon::default()
                        .path("icons/list-checks.svg")
                        .size(px(icon_size::META))
                        .text_color(muted),
                )
                .child(
                    div()
                        .text_small()
                        .text_color(muted)
                        .child(words::background_label(running, paused)),
                )
                .into_any_element(),
            words::background_tip(running, paused),
        )
    };
    ensemblr_ui::chrome::overlay(Popover::new("activity-background-popover"), cx)
        .anchor(Anchor::BottomRight)
        .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
        .track_focus(&handles.list_focus)
        .trigger_style(if facts.compact {
            StyleRefinement::default().flex_none()
        } else {
            StyleRefinement::default().flex_none().ml_auto()
        })
        .trigger(ghost(
            "activity-background-trigger",
            open,
            Tip::new(tip),
            line,
            cx,
        ))
        .open(open)
        .on_open_change(move |open: &bool, _, cx| {
            timeline.update(cx, |timeline, cx| {
                timeline.set_activity_popover(open.then_some(ActivityPopover::Background), cx);
            });
        })
        .content(move |_, window, cx| background::panel(&content, window, cx))
}
