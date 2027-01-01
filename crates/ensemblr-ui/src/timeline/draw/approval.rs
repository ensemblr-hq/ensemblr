//! A permission request: the attention card while it waits, with an accent
//! edge (`rounded_xl`, border, surface, `shadow_sm`): the call in words,
//! why it asks, what made it ask in mono, then Details on the left and the
//! answers on the right, Deny, the lasting allow and the one-time allow.
//! The card answers only by its buttons: Escape never takes a decision.
//! Once resolved, one line: the shield, the outcome word in ink, and why it
//! asked.

use crate::timeline::ApprovalOutcome;
use crate::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::{Column, frame};
use crate::icon_size::Row as _;
use crate::parts::{self, Dense as _, attention_card};
use crate::status_mark::{self as marks, Shape, Tone};
use crate::timeline::model::{Approval, ApprovalCard, Choice, ChoiceStyle, Id, ToolKind, WhyTone};
use crate::timeline::words;
use crate::type_ramp::TypeRamp as _;

/// How strongly a card that needs the user takes the accent on its edge.
pub const NEEDS_YOU_EDGE: f32 = 0.55;

/// The most of a call's input Details shows before it scrolls, in px.
const INPUT_HEIGHT: f32 = 120.;

/// `approval` at `id`, as its card or its line.
pub(super) fn approval(column: &Column, id: &Id, approval: &Approval, cx: &App) -> AnyElement {
    match approval {
        Approval::Pending(card) => approval_card(column, id, card, cx).into_any_element(),
        Approval::Resolved {
            outcome,
            word,
            sentence,
            trigger,
            sentence_after,
            lasting,
        } => resolved(
            id,
            (*outcome, word, sentence),
            (trigger.as_ref(), sentence_after.as_ref()),
            lasting.as_ref(),
            cx,
        ),
    }
}

/// The card of a permission request that waits, at `id`. An app that
/// shows it in the composer's place draws it there with this.
pub fn approval_card(column: &Column, id: &Id, card: &ApprovalCard, cx: &App) -> Div {
    let request = card.request.clone();
    let routine = matches!(card.why.as_ref().map(|why| why.tone), Some(WhyTone::Note));
    attention_card(cx)
        .border_color(marks::tone_color(Tone::Needs, cx).opacity(NEEDS_YOU_EDGE))
        .debug_selector(move || format!("permission-{request}"))
        .children(card.asker.as_ref().map(|asker| parts::asker(asker, cx)))
        .child(heading(card, cx))
        // A routine reason waits under Details with the raw input; any
        // other says why in the open.
        .when_some(card.why.clone().filter(|_| !routine || card.details_open), |card_, why| {
            card_.child(
                h_flex()
                    .debug_selector(|| "permission-why".to_owned())
                    .items_start()
                    .gap_2()
                    .text_body()
                    .when(why.tone == WhyTone::Note, |row| {
                        row.text_small().text_color(cx.theme().muted_foreground)
                    })
                    .when(why.tone == WhyTone::Warning, |row| {
                        row.font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().danger)
                            .child(Icon::new(IconName::TriangleAlert).small().flex_none())
                    })
                    .child(div().flex_1().min_w_0().child(why.sentence)),
            )
        })
        .children(card.trigger.clone().map(|trigger| quoted(trigger, cx)))
        .child(
            h_flex()
                .debug_selector(|| "permission-decision".to_owned())
                .flex_wrap()
                .justify_end()
                .gap_2()
                // Details opens the raw input; a card with none has no Details.
                .when(!card.input.is_empty(), |row| {
                    row.child(details_toggle(column, id, card))
                })
                .child(div().flex_grow_1())
                .child(answers(column, id, card)),
        )
        // An answer that reaches beyond this call (the lasting allow) sits
        // on a quieter row of its own, its scope beside it, apart from the
        // answers to this call.
        .children(card.choices.iter().filter(|choice| choice.tooltip.is_some()).map(
            |choice| {
                h_flex()
                    .debug_selector(|| "permission-lasting".to_owned())
                    .flex_wrap()
                    .justify_end()
                    .gap_3()
                    .child(
                        div()
                            .debug_selector(|| "permission-covers".to_owned())
                            .min_w_0()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .children(choice.tooltip.clone()),
                    )
                    .child(answer(column, id, &card.request, choice))
            },
        ))
        .children(card.reason.clone().map(|reason| {
            div()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(reason)
        }))
        .children(card.held.clone().map(|held| {
            h_flex()
                .items_start()
                .gap_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(IconName::Eye).small().flex_none())
                .child(div().flex_1().min_w_0().child(held))
        }))
        .when(card.details_open && !card.input.is_empty(), |card_| {
            card_.child(
                // The frame stays put around the scroller: the scrollbar
                // wrapper scrolls its element's own border with the text.
                div()
                    .rounded_md()
                    .bg(cx.theme().background)
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .id(SharedString::from(format!("permission-input-{}", card.request)))
                            .max_h(px(INPUT_HEIGHT))
                            .px_2()
                            .py_2()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_small()
                            .overflow_y_scrollbar()
                            .child(card.input.clone()),
                    ),
            )
        })
}

/// The card's head: the call's icon, what it does and what kind of thing
/// it is, and which of several requests it is.
fn heading(card: &ApprovalCard, cx: &App) -> Div {
    h_flex()
        .gap_2()
        .child(
            h_flex()
                .debug_selector(|| "permission-heading".to_owned())
                .flex_grow_1()
                .min_w_0()
                .gap_2()
                .child(kind_mark(card, cx))
                .child(
                    v_flex()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(card.title.clone()),
                        )
                        .children(card.subtitle.clone().map(|subtitle| {
                            div()
                                .text_small()
                                .text_color(cx.theme().muted_foreground)
                                .child(subtitle)
                        })),
                ),
        )
        .children(
            card.position
                .map(|(at, of)| frame::figure(format!("{at} of {of}"), cx)),
        )
}

/// The head's icon: the call's kind, or, for a call of no kind of its own
/// (the Quick panel's stand-in for one it can't show), the bell in the
/// attention colour that marks what needs the user everywhere else.
fn kind_mark(card: &ApprovalCard, cx: &App) -> AnyElement {
    if matches!(card.kind, ToolKind::Other) {
        return div()
            .debug_selector(|| "permission-bell".to_owned())
            .child(marks::glyph(
                Shape::NeedsYou,
                crate::icon_size::ROW,
                marks::tone_color(Tone::Needs, cx),
            ))
            .into_any_element();
    }
    frame::kind_icon(&card.kind)
        .medium()
        .text_color(cx.theme().muted_foreground)
        .into_any_element()
}

/// "Details", which shows the call's raw input under the card, or hides it.
fn details_toggle(column: &Column, id: &Id, card: &ApprovalCard) -> AnyElement {
    let toggle = column.actions.toggle.clone();
    let id = id.clone();
    Button::new(SharedString::from(format!(
        "permission-details-{}",
        card.request
    )))
    .dense()
    .ghost()
    .icon(if card.details_open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    })
    .label(words::DETAILS)
    .when_some(toggle, |button, toggle| {
        button.on_click(move |_, window, cx| toggle(&id, window, cx))
    })
    .into_any_element()
}

/// The answers, which wrap together, still on the right, when a line of
/// their own is too narrow for them.
fn answers(column: &Column, id: &Id, card: &ApprovalCard) -> Div {
    h_flex()
        .debug_selector(|| "permission-answers".to_owned())
        .flex_wrap()
        .justify_end()
        .max_w_full()
        .gap_2()
        .children(
            card.choices
                .iter()
                .filter(|choice| choice.tooltip.is_none())
                .map(|choice| answer(column, id, &card.request, choice)),
        )
}

/// One answer's button, named `<choice>-<request>`.
fn answer(column: &Column, id: &Id, request: &SharedString, choice: &Choice) -> AnyElement {
    let name = SharedString::from(format!("{}-{request}", choice.id));
    let selector = name.clone();
    let button = Button::new(name)
        .label(choice.label.clone())
        .loading(choice.loading)
        .disabled(choice.disabled);
    let button = match choice.style {
        ChoiceStyle::Primary => button.primary(),
        ChoiceStyle::Outline => button.outline(),
        ChoiceStyle::Ghost => button.ghost(),
    };
    let button = match choice.tooltip.clone() {
        Some(tooltip) => button.tip(tooltip),
        None => button,
    };
    let button = match column.actions.answer.clone() {
        Some(answer) => {
            let (id, picked) = (id.clone(), choice.id.clone());
            button.on_click(move |event, window, cx| {
                if event.click_count() <= 1 {
                    answer(&id, &picked, window, cx);
                }
            })
        }
        None => button,
    };
    h_flex()
        .debug_selector(move || selector.to_string())
        .child(button)
        .into_any_element()
}

/// What made the request ask, in mono on the sunken step.
fn quoted(trigger: SharedString, cx: &App) -> AnyElement {
    div()
        .debug_selector(|| "permission-trigger".to_owned())
        .min_w_0()
        .px_2()
        .py_2()
        .rounded_md()
        // A half-strength fill vanished on the dark card.
        .bg(parts::sunken(cx))
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .overflow_hidden()
        .child(trigger)
        .into_any_element()
}

/// A request that ended, as one quiet line: the shield, the outcome word in
/// ink, why it asked, what made it ask in mono and the words that follow it;
/// what a lasting allow covers goes under it.
///
/// `around` is the trigger and the words after it.
///
/// Each outcome has its own shield, so a run of them reads without the words.
/// `id` names the line, `lasting` is what a lasting allow covers, and `cx` gives
/// the theme.
fn resolved(
    id: &Id,
    (outcome, word, sentence): (ApprovalOutcome, &SharedString, &SharedString),
    around: (Option<&SharedString>, Option<&SharedString>),
    lasting: Option<&SharedString>,
    cx: &App,
) -> AnyElement {
    let (trigger, after) = around;
    let key = id.key.clone();
    v_flex()
        .debug_selector(move || format!("permission-line-{key}"))
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(
            h_flex()
                .min_h(px(frame::LINE))
                .gap_2()
                .child(frame::icon(
                    match outcome {
                        ApprovalOutcome::Allowed => Icon::default().path("icons/shield-check.svg"),
                        ApprovalOutcome::Denied => Icon::from(frame::Drawn::ShieldX),
                        ApprovalOutcome::Withdrawn => Icon::from(frame::Drawn::ShieldMinus),
                    },
                    cx,
                ))
                .child(frame::strong(word.clone(), cx))
                .children(
                    (!sentence.trim().is_empty())
                        .then(|| div().min_w_0().truncate().child(sentence.trim().to_owned())),
                )
                .children(trigger.map(|trigger| frame::mono(trigger.clone(), cx).flex_1()))
                .children(
                    after
                        .filter(|after| !after.trim().is_empty())
                        .map(|after| div().min_w_0().truncate().child(after.trim().to_owned())),
                ),
        )
        .children(lasting.map(|lasting| {
            div()
                .pl(px(frame::INDENT))
                .pb_1()
                .text_small()
                .child(lasting.clone())
        }))
        .into_any_element()
}
