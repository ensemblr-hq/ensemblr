//! A permission request (the design note's approval card): Concierge's
//! attention card with the diamond, "Claude Code wants to use Bash", which
//! of how many wait, why the Workspace asks, the call's input in mono on the
//! sunken step, and Deny, Allow for this session and Allow. The card answers
//! only by its buttons: Escape never takes a decision (DL §4.3), and a card
//! that appears while the user types must not take a stray Enter.

use ensemblr_client::PendingApproval;
use ensemblr_core::activity::NeedsYou;
use ensemblr_core::permission::{ApprovalAnswer, AskReason};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex};

use super::{Answer, AttentionCard};
use crate::strings::chat::timeline as words;
use crate::ui::chat::timeline::row;
use crate::ui::status_mark::status_mark;

/// The tallest the call's input gets before it scrolls.
const INPUT_MAX: f32 = 120.;

/// The card for `request`, `index` of `of` waiting.
pub(super) fn card(
    card: &AttentionCard,
    request: &PendingApproval,
    (index, of): (usize, usize),
    _: &Window,
    cx: &mut Context<'_, AttentionCard>,
) -> AnyElement {
    let agent = card.agent(cx);
    let answering = card.answering.is_some();
    let title = words::wants_to_use(agent, &request.tool);
    let theme = cx.theme();
    let card_element = ensemblr_ui::parts::attention_card(cx)
        .id("approval")
        .relative()
        .probe("approval")
        .key_context("ApprovalCard")
        // Holds the keyboard as it appears, but Tab goes on to the answers,
        // which wear the ring themselves: one ring, on the one answer.
        .track_focus(&card.focus.clone().tab_stop(false))
        .role(gpui::Role::Dialog)
        .aria_label(SharedString::from(title.clone()))
        .w_full()
        .child(
            h_flex()
                .gap_2()
                .child(status_mark(
                    ensemblr_core::activity::Mark::NeedsYou {
                        why: NeedsYou::Approval,
                    },
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    row::tabular(div())
                        .flex_none()
                        .text_small()
                        .text_color(theme.muted_foreground)
                        .child(words::position(index, of)),
                ),
        )
        .child(
            div()
                .text_body()
                .text_color(theme.muted_foreground)
                .child(words::why(request.reason)),
        )
        .child(
            // The frame stays put around the scroller: the scrollbar
            // wrapper scrolls its element's own background with the text.
            div().rounded_lg().bg(ensemblr_ui::parts::sunken(cx)).child(
                div()
                    .id("approval-input")
                    .max_h(px(INPUT_MAX))
                    .px_3()
                    .py_2()
                    .font_family(theme.mono_font_family.clone())
                    .text_small()
                    .overflow_y_scrollbar()
                    .child(row::input_text(&request.tool, &request.input)),
            ),
        )
        .children(card.failed.then(|| {
            ensemblr_ui::settings_parts::alert(
                gpui_component::IconName::CircleX,
                ensemblr_ui::theme::hues(cx).failed,
                words::APPROVAL_NOT_SENT,
                cx,
            )
        }))
        .child(
            h_flex()
                .flex_wrap()
                .justify_end()
                .gap_2()
                .child(button(card, request, ApprovalAnswer::Deny, answering, cx))
                // An Ask first Connector asks every call (ADR 0145): nothing
                // is kept for the Session.
                .when(request.reason != AskReason::ConnectorAskFirst, |row| {
                    row.child(button(
                        card,
                        request,
                        ApprovalAnswer::AllowForSession,
                        answering,
                        cx,
                    ))
                })
                .child(button(card, request, ApprovalAnswer::Allow, answering, cx)),
        );
    card_element.into_any_element()
}

/// One answer's button: Allow is the primary, the others outlined.
fn button(
    card: &AttentionCard,
    request: &PendingApproval,
    answer: ApprovalAnswer,
    answering: bool,
    cx: &mut Context<'_, AttentionCard>,
) -> impl IntoElement {
    let (label, key) = match answer {
        ApprovalAnswer::Allow => (words::ALLOW, "allow"),
        ApprovalAnswer::AllowForSession => (words::ALLOW_FOR_SESSION, "allow-for-session"),
        ApprovalAnswer::Deny => (words::DENY, "deny"),
    };
    let id = SharedString::from(format!("approval-{key}-{}", request.request));
    let button = Button::new(id.clone()).dense().label(label).probe(id);
    let button = if answer == ApprovalAnswer::Allow {
        button
            .primary()
            .loading(answering && card.answering.is_some())
    } else {
        button.outline()
    };
    let request = request.request.clone();
    button
        .disabled(answering)
        .on_click(cx.listener(move |card, _, _, cx| {
            card.answer(request.clone(), Answer::Approval(answer), cx);
        }))
}

/// Presses `answer`'s button on the request shown, for the tests.
#[cfg(test)]
pub(super) fn press(
    card: &mut AttentionCard,
    answer: ApprovalAnswer,
    cx: &mut Context<'_, AttentionCard>,
) {
    let Some(request) = card.waiting.approvals.first().cloned() else {
        return;
    };
    card.answer(request, Answer::Approval(answer), cx);
}

/// The request shown, which of how many, for the tests.
#[cfg(test)]
pub(super) fn shown(card: &AttentionCard, cx: &gpui::App) -> Option<(String, usize, usize)> {
    let detail = card.timeline.read(cx).detail()?;
    match crate::model::chat::slot(detail) {
        crate::model::chat::Slot::Approval { index, of } => detail
            .approvals
            .get(index)
            .map(|request| (request.request.clone(), index, of)),
        _ => None,
    }
}
