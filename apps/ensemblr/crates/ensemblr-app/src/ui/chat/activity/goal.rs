//! The goal's popover: the objective, the status the Harness reported, its
//! usage and last reason, and the actions that change it.

use ensemblr_client::{GoalCapability, GoalChange, GoalStatus, GoalView};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex, v_flex};

use super::format::goal_usage;
use super::{GOAL_WIDTH, Handles};
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::activity as words;

/// The ink a status is drawn in: quiet while it works, waits or stopped
/// short (the design language never draws a warning hue), the finished
/// green once it is reached.
pub(super) fn status_ink(status: &GoalStatus, cx: &App) -> Hsla {
    match status {
        GoalStatus::Complete => ensemblr_ui::theme::hues(cx).finished_text,
        _ => cx.theme().muted_foreground,
    }
}

/// The popover's body when it shows the goal: [`super::editor`] draws the
/// form instead.
pub(super) fn panel(handles: &Handles, cx: &App) -> AnyElement {
    let held = handles.timeline.read(cx);
    let activity = held.activity();
    let ui = held.activity_ui();
    let stale = activity.stale;
    let problem = ui.goal_failure.as_ref().map(words::failure);
    let body = v_flex().w(px(GOAL_WIDTH)).gap_3();
    let Some(goal) = activity.goal.as_ref() else {
        return body
            .child(title(cx))
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        if activity.capabilities.goal == GoalCapability::SlashCommand {
                            words::NO_GOAL_UNKNOWN
                        } else {
                            words::NO_GOAL
                        },
                    ),
            )
            .child(actions_for_none(
                &handles.timeline,
                activity.capabilities.goal,
                stale,
                cx,
            ))
            .into_any_element();
    };
    body.child(title(cx))
        .child(objective(goal, cx))
        .child(facts(goal, stale, cx))
        .when_some(problem, |body, problem| {
            body.child(
                div()
                    .text_small()
                    .text_color(cx.theme().danger)
                    .child(problem),
            )
        })
        .child(actions(
            &handles.timeline,
            goal,
            activity.capabilities.goal,
            (ui.goal_pending, stale),
            cx,
        ))
        .into_any_element()
}

/// The popover's title.
fn title(cx: &App) -> impl IntoElement {
    div()
        .text_body()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().foreground)
        .child(words::GOAL)
}

/// The objective, in full, scrolling past a few lines.
fn objective(goal: &GoalView, cx: &App) -> impl IntoElement {
    div()
        .id("activity-goal-objective")
        .max_h(px(96.))
        .overflow_y_scroll()
        .text_reading()
        .text_color(cx.theme().foreground)
        .child(goal.objective.clone())
}

/// The rows under the objective: status, usage and the last reason.
fn facts(goal: &GoalView, stale: bool, cx: &App) -> impl IntoElement {
    let status = words::goal_status(&goal.status);
    let tip = if stale {
        words::GOAL_STALE_TIP.get()
    } else {
        words::goal_status_tip(&goal.status)
    };
    v_flex()
        .gap_1()
        .child(fact(
            words::STATUS.get(),
            div()
                .id("activity-goal-status")
                .flex()
                .text_color(status_ink(&goal.status, cx))
                .child(match goal.status {
                    GoalStatus::Blocked | GoalStatus::UsageLimited | GoalStatus::BudgetLimited => {
                        super::trigger::glyph_words(
                            Icon::default().path("icons/clock.svg"),
                            status,
                            status_ink(&goal.status, cx),
                        )
                    }
                    GoalStatus::Paused => super::trigger::glyph_words(
                        Icon::default().path("icons/pause.svg"),
                        status,
                        status_ink(&goal.status, cx),
                    ),
                    _ => div().child(status).into_any_element(),
                })
                .tip(Tip::new(tip)),
            cx,
        ))
        .when_some(goal_usage(goal), |rows, usage| {
            rows.child(fact(words::USAGE.get(), div().child(usage), cx))
        })
        .when_some(goal.last_reason.clone(), |rows, reason| {
            rows.child(fact(words::LAST_REASON.get(), div().child(reason), cx))
        })
}

/// A labelled row; a label longer than its column keeps one line and
/// moves its value over.
fn fact(label: &'static str, value: impl IntoElement, cx: &App) -> impl IntoElement {
    h_flex()
        .items_start()
        .gap_3()
        .text_small()
        .child(
            div()
                .min_w(px(76.))
                .flex_none()
                .whitespace_nowrap()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(div().min_w_0().flex_1().child(value))
}

/// What a goal action says when it is off.
fn off_reason(capability: GoalCapability, pending: bool, stale: bool) -> Option<&'static str> {
    if capability == GoalCapability::None {
        Some(words::NO_GOAL_SUPPORT.get())
    } else if stale {
        Some(words::STALE_OFF.get())
    } else if pending {
        Some(words::GOAL_PENDING.get())
    } else {
        None
    }
}

/// Edit, Clear, and on a Harness with a native goal, Pause or Resume.
fn actions(
    timeline: &Entity<SessionTimeline>,
    goal: &GoalView,
    capability: GoalCapability,
    (pending, stale): (bool, bool),
    cx: &App,
) -> impl IntoElement {
    let off = off_reason(capability, pending, stale);
    let edit = {
        let timeline = timeline.clone();
        action(
            "activity-goal-edit",
            words::EDIT.get(),
            words::EDIT_TIP.get(),
            off,
        )
        .on_click(move |_, _, cx| {
            timeline.update(cx, |timeline, cx| {
                timeline.set_activity_popover(Some(ActivityPopover::GoalEditor), cx);
            });
        })
    };
    let clear = {
        let timeline = timeline.clone();
        destructive(
            "activity-goal-clear",
            words::CLEAR.get(),
            words::CLEAR_TIP.get(),
            off,
            cx,
        )
        .on_click(move |_, _, cx| {
            timeline.update(cx, |timeline, cx| {
                timeline.change_goal(GoalChange::Clear, cx)
            });
        })
    };
    let flip = flip_of(&goal.status).filter(|_| capability == GoalCapability::Native);
    h_flex()
        .justify_end()
        .gap_2()
        .child(edit)
        .when_some(flip, |row, (label, tip, change)| {
            let timeline = timeline.clone();
            row.child(
                action("activity-goal-flip", label, tip, off).on_click(move |_, _, cx| {
                    let change = change.clone();
                    timeline.update(cx, |timeline, cx| timeline.change_goal(change, cx));
                }),
            )
        })
        .child(clear)
        .text_color(cx.theme().foreground)
}

/// A button of the goal's row: off with its reason, or with its tooltip.
fn action(
    id: &'static str,
    label: &'static str,
    tip: &'static str,
    off: Option<&'static str>,
) -> Button {
    Button::new(id)
        .dense()
        .outline()
        .label(label)
        .disabled(off.is_some())
        .tip(Tip::new(off.unwrap_or(tip)))
}

/// A destructive button of the goal's row: a ghost in failed text while it
/// is on, placed last.
fn destructive(
    id: &'static str,
    label: &'static str,
    tip: &'static str,
    off: Option<&'static str>,
    cx: &App,
) -> Button {
    Button::new(id)
        .dense()
        .ghost()
        .when(off.is_none(), |button| {
            button.text_color(ensemblr_ui::theme::hues(cx).failed_text)
        })
        .label(label)
        .disabled(off.is_some())
        .tip(Tip::new(off.unwrap_or(tip)))
}

/// What the Pause or Resume button is for a goal in `status`: its label,
/// its tooltip and the change it sends; none once the goal is complete.
fn flip_of(status: &GoalStatus) -> Option<(&'static str, &'static str, GoalChange)> {
    match status {
        GoalStatus::Paused => Some((
            words::RESUME.get(),
            words::RESUME_TIP.get(),
            GoalChange::Resume,
        )),
        GoalStatus::Complete => None,
        _ => Some((
            words::PAUSE.get(),
            words::PAUSE_TIP.get(),
            GoalChange::Pause,
        )),
    }
}

/// The popover with no goal: Set goal opens the editor. Where the Harness
/// never reports a goal, Clear stays on and says why.
fn actions_for_none(
    timeline: &Entity<SessionTimeline>,
    capability: GoalCapability,
    stale: bool,
    cx: &App,
) -> impl IntoElement {
    let off = off_reason(capability, false, stale);
    let set = {
        let timeline = timeline.clone();
        action(
            "activity-goal-set",
            words::SET_GOAL.get(),
            words::SET_GOAL_TIP.get(),
            off,
        )
        .on_click(move |_, _, cx| {
            timeline.update(cx, |timeline, cx| {
                timeline.set_activity_popover(Some(ActivityPopover::GoalEditor), cx);
            });
        })
    };
    let timeline = timeline.clone();
    h_flex()
        .justify_end()
        .gap_2()
        .text_color(cx.theme().foreground)
        .child(set)
        .when(capability == GoalCapability::SlashCommand, |row| {
            row.child(
                destructive(
                    "activity-goal-clear-unknown",
                    words::CLEAR_GOAL.get(),
                    words::CLEAR_UNKNOWN_TIP.get(),
                    stale.then_some(words::STALE_OFF.get()),
                    cx,
                )
                .on_click(move |_, _, cx| {
                    timeline.update(cx, |timeline, cx| {
                        timeline.change_goal(GoalChange::Clear, cx);
                    });
                }),
            )
        })
}

/// The trigger's one line of text for a goal: the objective, collapsed to
/// one line.
pub(super) fn one_line(objective: &str) -> SharedString {
    objective
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goal_is_paused_or_resumed_and_a_complete_one_is_neither() {
        assert_eq!(
            flip_of(&GoalStatus::Active).map(|f| f.2),
            Some(GoalChange::Pause)
        );
        assert_eq!(
            flip_of(&GoalStatus::Blocked).map(|f| f.2),
            Some(GoalChange::Pause)
        );
        assert_eq!(
            flip_of(&GoalStatus::Paused).map(|f| f.2),
            Some(GoalChange::Resume)
        );
        assert!(flip_of(&GoalStatus::Complete).is_none());
    }

    #[test]
    fn a_goal_action_is_off_without_goal_support_or_while_a_change_is_on_its_way() {
        assert_eq!(
            off_reason(GoalCapability::None, false, false),
            Some(words::NO_GOAL_SUPPORT.get())
        );
        assert_eq!(
            off_reason(GoalCapability::Native, true, false),
            Some(words::GOAL_PENDING.get())
        );
        assert_eq!(off_reason(GoalCapability::SlashCommand, false, false), None);
        assert_eq!(
            off_reason(GoalCapability::Native, false, true),
            Some(words::STALE_OFF.get())
        );
    }

    #[test]
    fn the_objective_shows_on_one_line() {
        assert_eq!(
            one_line("Fix the\n  parser\tnow").as_ref(),
            "Fix the parser now"
        );
    }
}
