//! Subagent cards in the Task's history: one line per Subagent, with what
//! Claude asked of it, how far it got, how long it has taken and how many
//! tools it called. A click opens a card to show the Subagent's steps under
//! it, drawn as a finished turn's steps are, then its result.

use concierge_client::Author;
use ensemblr_ui::parts::SmallText as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::rows::{count, elapsed};
use crate::model::subagents::{self, Brief, SubagentState};
use crate::model::timeline::Item;
use crate::ui::keyboard::Reach as _;
use crate::ui::parts::{heading, muted, no_text_selection, now_ms};
use crate::ui::task_view::history::{TOOL_ROW_HEIGHT, state_mark};
use crate::ui::task_view::message::{Files, message};
use crate::ui::task_view::{ROW_GAP, TaskView};

/// The space between the cards of Subagents started together.
const STACK_GAP: f32 = 4.;

/// The least width a Subagent's description keeps before its kind, facts and
/// the rest give way.
const DESCRIPTION_MIN_WIDTH: f32 = 64.;

/// What a card's row says about its Subagent.
#[derive(Debug, Clone, Copy)]
pub(super) struct Card {
    /// Where it is.
    pub(super) state: SubagentState,
    /// How many tools it called.
    pub(super) tools: usize,
    /// Whether the user opened it.
    pub(super) open: bool,
    /// Whether another card of the same group sits close under it.
    pub(super) stacked: bool,
}

/// The card of the Subagent Claude started with the call at `item`.
pub(super) fn subagent_card(
    view: &Entity<TaskView>,
    item: usize,
    card: Card,
    cx: &App,
) -> AnyElement {
    let timeline = view.read(cx).model.read(cx).timeline();
    let Some(Item::Tool(call)) = timeline.items().get(item) else {
        return div().into_any_element();
    };
    let brief = Brief::of(call);
    let took = subagents::took(timeline, item, card.state, now_ms());
    let facts = [Some(count(card.tools, "tool call")), took.map(elapsed)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let call = call.call.clone();
    let view = view.downgrade();
    no_text_selection(h_flex().id(("subagent", item)).reachable())
        .debug_selector(move || format!("subagent-{item}"))
        .h(px(TOOL_ROW_HEIGHT))
        .gap_2()
        .px_2p5()
        .rounded_lg()
        .bg(cx.theme().muted.opacity(0.5))
        .text_body()
        .cursor_pointer()
        .hover(|style| style.bg(cx.theme().muted.opacity(0.8)))
        // Under the row's own gap, so the group reads as one stack.
        .when(card.stacked, |row| row.mb(px(STACK_GAP - ROW_GAP)))
        .on_click(move |_, _, cx| {
            let _gone = view.update(cx, |view, cx| view.toggle_tool(&call, cx));
        })
        .child(
            Icon::new(IconName::Bot)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            div()
                .min_w(px(DESCRIPTION_MIN_WIDTH))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(brief.description),
        )
        .child(
            // The kind gives way first.
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .children(brief.kind),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(facts),
        )
        .child(state_mark(card.state, cx))
        .child(
            Icon::new(if card.open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .small()
            .text_color(cx.theme().muted_foreground),
        )
        .into_any_element()
}

/// The end of the opened card at `item`: the Subagent's result as the
/// Markdown it wrote, or, with no steps and no result, a word on why there
/// is nothing to show.
pub(super) fn subagent_end(
    view: &Entity<TaskView>,
    item: usize,
    state: SubagentState,
    cx: &mut App,
) -> AnyElement {
    let result = match view.read(cx).model.read(cx).timeline().items().get(item) {
        Some(Item::Tool(call)) => call.result.clone(),
        _ => None,
    };
    let Some(result) = result else {
        let why = if state == SubagentState::Stopped {
            "Stopped before it reported anything."
        } else {
            "Nothing to show yet."
        };
        return muted(why, cx).into_any_element();
    };
    let label = if result.refused {
        heading("Refused", cx).into_any_element()
    } else if result.failed {
        div()
            .text_small()
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().danger)
            .child("Failed")
            .into_any_element()
    } else {
        heading("Result", cx).into_any_element()
    };
    // Keyed by the card's item, which no message of its own uses.
    let body = message(
        view,
        item,
        (Author::Claude, None),
        &result.output,
        Files::default(),
        false,
        cx,
    );
    v_flex().gap_1().child(label).child(body).into_any_element()
}
