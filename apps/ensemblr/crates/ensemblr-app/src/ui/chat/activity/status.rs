//! The live status's trigger and popover (phase 23): Retrying with its
//! attempt and countdown, Compacting, and Not responding, at the strip's
//! left before the goal. Its popover holds the Harness's last error and,
//! for Not responding, Stop and Restart.

use ensemblr_client::LiveStatus;
use ensemblr_ui::icon_size;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::status_mark::{Tone, tone_color};
use ensemblr_ui::tooltip::Tip;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, AnyElement, App, FontWeight, IntoElement, ParentElement as _, StyleRefinement,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::trigger::{ghost, raised};
use super::{Facts, Handles, STATUS_WIDTH};
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::status as words;
use crate::ui::chat::timeline::row::tabular;

/// What the trigger's countdown needs of the strip, in px, before it drops
/// so the goal doesn't truncate first.
pub(super) const COUNTDOWN_ROOM: f32 = 300.;

/// The status trigger and its popover. `now` is the clock in milliseconds
/// since the Unix epoch; `countdown` says whether the strip has room for
/// the part after the dot.
pub(super) fn status_half(
    handles: &Handles,
    facts: &Facts,
    countdown: bool,
    cx: &App,
) -> impl IntoElement {
    let open = facts.popover == Some(ActivityPopover::Status);
    let timeline = handles.timeline.clone();
    let content = handles.clone();
    let status = facts.status.clone();
    let line = status
        .as_ref()
        .map(|status| words::status_label(status, facts.now, countdown && !facts.compact))
        .unwrap_or_default();
    let tip = status
        .as_ref()
        .map(|status| words::status_tip(status, harness_of(handles, cx)))
        .unwrap_or_default();
    raised(Popover::new("activity-status-popover"), cx)
        .anchor(Anchor::BottomLeft)
        .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
        .trigger_style(StyleRefinement::default().flex_none())
        .trigger(ghost(
            "activity-status-trigger",
            open,
            (Tip::new(tip), line.clone()),
            trigger_line(status.as_ref(), line, cx),
            cx,
        ))
        .open(open)
        .on_open_change(move |open: &bool, _, cx| {
            timeline.update(cx, |timeline, cx| {
                timeline.set_activity_popover(open.then_some(ActivityPopover::Status), cx);
            });
        })
        .content(move |_, window, cx| panel(&content, window, cx))
}

/// The Harness of the Session `handles` belong to: its timeline's summary,
/// or the store's while the timeline has none.
fn harness_of(handles: &Handles, cx: &App) -> Option<ensemblr_core::HarnessId> {
    let held = handles.timeline.read(cx);
    held.summary().map(|summary| summary.harness).or_else(|| {
        crate::ui::chat::timeline::row::app(cx).and_then(|app| {
            app.read(cx)
                .store()
                .sessions
                .get(&held.session())
                .map(|summary| summary.harness)
        })
    })
}

/// The trigger's mark and `line`: a spinner while compacting, the clock
/// otherwise, muted, except in attention yellow while the Harness is not
/// responding.
fn trigger_line(status: Option<&LiveStatus>, line: String, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let clock_tone = if matches!(status, Some(LiveStatus::Unresponsive { .. })) {
        tone_color(Tone::Needs, cx)
    } else {
        muted
    };
    let mark = match status {
        Some(LiveStatus::Compacting) => {
            ensemblr_ui::status_mark::spinner(icon_size::META, muted).into_any_element()
        }
        _ => Icon::default()
            .path("icons/clock.svg")
            .size(px(icon_size::META))
            .text_color(clock_tone)
            .into_any_element(),
    };
    h_flex()
        .flex_none()
        .gap_1()
        .child(mark)
        .child(
            tabular(div())
                .flex_none()
                .text_small()
                .text_color(cx.theme().foreground)
                .child(line),
        )
        .into_any_element()
}

/// The popover's body for the status the Session has now.
fn panel(handles: &Handles, window: &mut Window, cx: &mut App) -> AnyElement {
    let held = handles.timeline.read(cx);
    let status = held.activity().status.clone();
    let agent = harness_of(handles, cx);
    let body = v_flex().w(px(STATUS_WIDTH)).gap_3();
    let Some(status) = status else {
        return body.into_any_element();
    };
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    let title = match status {
        LiveStatus::Retrying { .. } => words::RETRYING_TITLE,
        LiveStatus::Compacting => words::COMPACTING_TITLE,
        LiveStatus::Unresponsive { .. } => words::UNRESPONSIVE_TITLE,
    };
    let rows = rows(&status, now, cx);
    let actions = matches!(status, LiveStatus::Unresponsive { .. })
        .then(|| actions(&handles.timeline, agent, window.window_handle(), cx));
    body.child(
        div()
            .text_body()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().foreground)
            .child(title),
    )
    .child(
        div()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(words::status_body(&status, agent)),
    )
    .child(rows)
    .children(actions)
    .into_any_element()
}

/// The facts under the popover's text: the attempt's next time, how long
/// the Harness has been silent, and the last error in an output box with
/// its HTTP status on its own line.
fn rows(status: &LiveStatus, now: i64, cx: &App) -> AnyElement {
    let mut column = v_flex().gap_2();
    match status {
        LiveStatus::Retrying {
            next_at, detail, ..
        } => {
            if let Some(at) = next_at {
                column = column.child(fact(words::NEXT_ATTEMPT.get(), words::clock(at - now), cx));
            }
            if let Some(detail) = detail {
                let lines: Vec<String> = detail.text.lines().map(str::to_owned).collect();
                column = column
                    .child(fact(words::LAST_ERROR.get(), String::new(), cx))
                    .child(ensemblr_ui::commands::output_box(
                        "activity-status-detail",
                        lines,
                        "",
                        cx,
                    ))
                    .children(detail.http_status.map(|code| {
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(crate::strings::chat::problems::http_status(code))
                    }));
            }
        }
        LiveStatus::Unresponsive { since } => {
            column = column.child(fact(
                words::SILENT_FOR.get(),
                words::minutes(now - since),
                cx,
            ));
        }
        LiveStatus::Compacting => {}
    }
    column.into_any_element()
}

/// A label and its value on one line; a label longer than its column
/// moves its value over rather than wrap.
fn fact(label: &'static str, value: String, cx: &App) -> AnyElement {
    h_flex()
        .gap_3()
        .text_small()
        .child(
            div()
                .min_w(px(96.))
                .flex_none()
                .whitespace_nowrap()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            tabular(div())
                .min_w_0()
                .text_color(cx.theme().foreground)
                .child(value),
        )
        .into_any_element()
}

/// Restart first, the primary, then Stop, each with one line on what it
/// does, for a Harness that went silent.
fn actions(
    timeline: &gpui::Entity<SessionTimeline>,
    agent: Option<ensemblr_core::HarnessId>,
    window: gpui::AnyWindowHandle,
    cx: &App,
) -> AnyElement {
    let (stopper, restarter) = (timeline.clone(), timeline.clone());
    let line = |text: String| {
        div()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(text)
    };
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .items_start()
                .child(
                    Button::new("activity-status-restart")
                        .primary()
                        .dense()
                        .label(words::restart(agent))
                        .on_click(move |_, _, cx| {
                            SessionTimeline::restart_harness(&restarter, window, cx);
                        }),
                )
                .child(line(words::RESTART_LINE.get().to_owned())),
        )
        .child(
            v_flex()
                .gap_1()
                .items_start()
                .child(
                    Button::new("activity-status-stop")
                        .outline()
                        .dense()
                        .label(words::STOP)
                        .on_click(move |_, _, cx| {
                            SessionTimeline::stop_turn(&stopper, window, cx);
                        }),
                )
                .child(line(words::stop_line(agent))),
        )
        .into_any_element()
}
