//! A sub-agent's card on the surface step: its mark, what it was asked, its
//! kind, "14 steps · 2m 11s" and a chevron. Cards started together share
//! one frame, split by hairlines. Opened, its steps follow in the same frame
//! as ledger lines, and then its result as Markdown, or why it failed as the
//! failure row. A finished one's mark is the check in ink, not green. A
//! running one the user can stop has a Stop of its own.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Styled,
    div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, v_flex};

use super::{Column, frame, notes, text};
use crate::harness_mark::Mark;
use crate::parts::Dense as _;
use crate::probe::Probe as _;
use crate::space;
use crate::timeline::actions::TextPart;
use crate::timeline::model::{CallState, Id, InCard, Line, SubAgent, SubAgentResult};
use crate::timeline::words;
use crate::tooltip::Tipped as _;
use crate::type_ramp::TypeRamp as _;
use crate::words::msg;

/// The least width what it was asked keeps before the rest gives way.
const ASKED_MIN_WIDTH: f32 = 64.;

/// How far the Stop button reaches past its icon on either side, so that the
/// icon sits in the column of the other cards' marks.
const STOP_REACH: f32 = (crate::parts::DENSE_CONTROL - frame::ICON) / 2.;

/// The room the Stop button's focus ring gets beside the card's figures.
const STOP_RING: f32 = 4.;

/// The card of `card` at `id`; `joined` when a stacked card sits right
/// above it. Cards that touch read as one block: the first rounds only its
/// top, the last only its bottom, those between neither, and a hairline
/// parts each from the next. An opened card's own lines close its frame
/// ([`in_frame`]). Its hover keeps its corners, so it stays in
/// its own band. Where the column is narrow the kind gives way first, and
/// its tooltip has it whole.
pub(super) fn card(
    column: &Column,
    id: &Id,
    card: &SubAgent,
    joined: bool,
    cx: &App,
) -> AnyElement {
    let key = id.key.clone();
    let mark = match card.state {
        CallState::Done => Some(frame::done_mark(cx)),
        ref state => frame::state_mark(state, cx),
    };
    let line = frame::line("subagent", id, cx)
        .debug_selector(move || format!("subagent-{key}"))
        // The line's own reach into the gutter, so its icon, figures and
        // mark sit in the same columns as every other line's.
        .h(px(frame::LINE + 4.))
        .bg(cx.theme().secondary)
        .when(joined, Styled::rounded_t_none)
        .when(card.stacked || card.open, Styled::rounded_b_none)
        .when(card.stacked && !card.open, |line| {
            line.border_b_1().border_color(cx.theme().border)
        })
        .child(icon(card.mark, cx))
        .child(
            div()
                .min_w(px(ASKED_MIN_WIDTH))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(card.asked.clone()),
        )
        .child(
            div()
                .id(frame::element_id("subagent-kind", id))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_small()
                .when_some(card.kind.clone(), |kind, whole| {
                    kind.tip(whole.clone()).child(whole)
                }),
        )
        .child(frame::figure(
            words::sub_agent_facts(card.steps, card.took),
            cx,
        ))
        .children(mark)
        .children(stop(column, id, card))
        .child(frame::chevron(card.open, cx));
    frame::toggles(line, column, id, cx).into_any_element()
}

/// `step`, drawn from `line`, on its opened card's surface and as wide as its
/// head: the last one closes the frame, or parts it from the next card with a
/// hairline. A line of no card stays as it is.
pub(super) fn in_frame(step: AnyElement, line: &Line, cx: &App) -> AnyElement {
    if line.in_card == InCard::Outside {
        return step;
    }
    let source = line.id.source;
    let frame = div()
        .debug_selector(move || format!("in-card-{source}"))
        .mx(px(-frame::INSET))
        .px(px(frame::INSET))
        .bg(cx.theme().secondary)
        .child(step);
    match line.in_card {
        InCard::Outside | InCard::Inside => frame,
        InCard::Last { stacked: false } => frame.pb(px(space::STACK)).rounded_b_lg(),
        InCard::Last { stacked: true } => frame
            .pb(px(space::STACK))
            .border_b_1()
            .border_color(cx.theme().border),
    }
    .into_any_element()
}

/// A card's icon: the logo `mark`, in its brand's colour when it has one, or
/// else a robot.
fn icon(mark: Option<Mark>, cx: &App) -> Icon {
    let Some(mark) = mark else {
        return frame::icon(IconName::Bot, cx);
    };
    let icon = frame::icon(mark.icon(), cx);
    match mark.color() {
        Some(color) => icon.text_color(color),
        None => icon,
    }
}

/// The Stop button of `card` at `id`, through `column`'s action: none unless
/// it runs, it can be stopped and the app can stop it. It doesn't open the
/// card.
fn stop(column: &Column, id: &Id, card: &SubAgent) -> Option<AnyElement> {
    let stop = column
        .actions
        .stop
        .clone()
        .filter(|_| card.stoppable && card.state == CallState::Running)?;
    let (key, probed, id) = (id.key.clone(), id.clone(), id.clone());
    let button = Button::new(frame::element_id("stop-subagent", &id))
        .ghost()
        .dense()
        .icon(frame::Drawn::Stop)
        .accessibility_label(words::STOP_SUB_AGENT)
        .tip(words::STOP_SUB_AGENT)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            stop(&id, window, cx);
        });
    Some(
        div()
            .debug_selector(move || format!("stop-subagent-{key}"))
            .relative()
            .flex_none()
            .ml(px(STOP_RING - STOP_REACH))
            .mr(px(-STOP_REACH))
            .child(button)
            .probe(format!("stop-subagent-{}", probed.key))
            .into_any_element(),
    )
}

/// An opened card's end: its report as Markdown, why it failed and what to do
/// about it, or a word on why there is nothing to show.
pub(super) fn result(
    column: &Column,
    id: &Id,
    result: &SubAgentResult,
    cx: &mut App,
) -> AnyElement {
    match result {
        SubAgentResult::Nothing(why) => div()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(why.clone())
            .into_any_element(),
        SubAgentResult::Failed(failure) => notes::failure(column, id, failure, cx),
        SubAgentResult::Reported { markdown, refused } => {
            let label = if *refused {
                frame::label(msg("ui-timeline-draw-refused"), cx)
            } else {
                frame::label(msg("ui-timeline-draw-result"), cx)
            };
            let body = text::text(column, id, TextPart::Report, markdown, cx);
            v_flex()
                .gap_1()
                .pl(px(frame::INDENT))
                .child(label)
                .child(body)
                .into_any_element()
        }
    }
}
