//! What the agent said: Markdown with no frame, in the shared renderer. A
//! turn's final answer has a row of quiet actions under it, Copy and, in
//! its menu, Copy as plain text: always shown on the newest answer, on
//! hover on earlier ones, its line there either way so the row keeps its
//! height. Also what a local command printed, quieter, under its name.

use crate::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::{Column, ROW_GROUP, frame, text};
use crate::menu::{Menu, Row};
use crate::parts::Dense as _;
use crate::probe::Probe as _;
use crate::timeline::actions::TextPart;
use crate::timeline::model::{Answer, Id, Printed};
use crate::timeline::words;
use crate::type_ramp::TypeRamp as _;

/// The answer `answer` at `id`.
pub(super) fn answer(column: &Column, id: &Id, answer: &Answer, cx: &mut App) -> AnyElement {
    let part = if answer.streaming {
        TextPart::Streaming
    } else {
        TextPart::Answer
    };
    let body = text::text(column, id, part, &answer.markdown, cx);
    let stopped = answer.stopped.then(|| {
        div()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(words::STOPPED)
    });
    if !answer.last && !answer.stopped {
        return body;
    }
    v_flex()
        .gap_1()
        .child(body)
        .children(stopped)
        .when(answer.last, |column_| {
            column_.child(actions(column, id, answer))
        })
        .into_any_element()
}

/// The final answer's actions: Copy, and its menu with Copy as plain text.
fn actions(column: &Column, id: &Id, answer: &Answer) -> AnyElement {
    let shown = answer.latest || answer.copied;
    let key = id.key.clone();
    let copy = column.actions.copy.clone().map(|copy| {
        let id = id.clone();
        Button::new(frame::element_id("copy-answer", &id))
            .ghost()
            .dense()
            .icon(if answer.copied {
                IconName::Check
            } else {
                IconName::Copy
            })
            .tip(if answer.copied {
                words::COPIED
            } else {
                words::COPY
            })
            .on_click(move |_, window, cx| copy(&id, window, cx))
    });
    let plain = column.actions.copy_plain.clone().map(|copy_plain| {
        let id = id.clone();
        Button::new(frame::element_id("copy-more", &id))
            .probe("copy-more")
            .ghost()
            .dense()
            .icon(IconName::ChevronDown)
            .tip(words::MORE_COPY)
            .dropdown_menu(move |menu, window, cx| {
                let (id, copy_plain) = (id.clone(), copy_plain.clone());
                Menu::new()
                    .row(
                        Row::new(words::COPY_PLAIN)
                            .on_click(move |_, window, cx| copy_plain(&id, window, cx)),
                    )
                    .build(menu, window, cx)
            })
    });
    h_flex()
        .debug_selector(move || format!("copy-answer-{key}"))
        .gap_1()
        .when(!shown, |row| {
            row.invisible()
                .group_hover(ROW_GROUP, gpui::Styled::visible)
        })
        .children(copy)
        .children(plain)
        .into_any_element()
}

/// What a local command printed: quieter than an answer, set off by a rule,
/// under the command's name, unless the label is empty.
pub(super) fn printed(column: &Column, id: &Id, printed: &Printed, cx: &mut App) -> AnyElement {
    let body = text::text(column, id, TextPart::Printed, &printed.markdown, cx);
    v_flex()
        .gap_1()
        .pl_3()
        .border_l_2()
        .border_color(cx.theme().border)
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .children((!printed.label.is_empty()).then(|| frame::mono(printed.label.clone(), cx)))
        .child(body)
        .into_any_element()
}
