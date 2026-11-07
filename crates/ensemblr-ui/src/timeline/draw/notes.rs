//! The column's quieter entries: thinking, a notice between two hairlines,
//! a checkpoint, a failure with only the recoveries it earns, and the line
//! under a prompt that wasn't sent.

use crate::probe::Probe as _;
use crate::tooltip::Tipped as _;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use super::{Column, frame, text};
use crate::menu::{Menu, Row};
use crate::parts::Dense as _;
use crate::settings_parts::choices as pick;
use crate::status_mark::{self as marks, Shape, Tone};
use crate::timeline::actions::OnChoice;
use crate::timeline::actions::TextPart;
use crate::timeline::model::{
    Checkpoint, ChoiceStyle, Failure, Id, MenuChoice, Notice, Recovery, Thinking,
};
use crate::timeline::words;
use crate::type_ramp::TypeRamp as _;

/// The shortest a notice's hairlines get beside a notice that wraps.
const NOTICE_RULE: f32 = 24.;

/// Thinking: one line, "Thought for 12s", that opens to its text in
/// secondary, indented to the label. While it streams, its last
/// sentence.
pub(super) fn thinking(column: &Column, id: &Id, thinking: &Thinking, cx: &mut App) -> AnyElement {
    let label: SharedString = if thinking.streaming {
        last_sentence(&thinking.text).into()
    } else {
        words::thought_for(thinking.took).into()
    };
    let line = frame::line("thinking", id, cx)
        .child(frame::icon(frame::Drawn::Brain, cx))
        .child(div().flex_1().min_w_0().truncate().child(label))
        // No spinner of its own: the working row below says Thinking. The
        // chevron's place is kept, so the line ends where the others do.
        .when(thinking.streaming, |line| line.child(frame::chevron_slot()))
        .when(!thinking.streaming, |line| {
            line.child(frame::chevron(thinking.open, cx))
        });
    let line = if thinking.streaming {
        line.into_any_element()
    } else {
        frame::toggles(line, column, id, cx).into_any_element()
    };
    if !thinking.open || thinking.streaming {
        return line;
    }
    let body = text::text(column, id, TextPart::Thinking, &thinking.text, cx);
    v_flex()
        .child(line)
        .child(
            div()
                .pl(px(frame::INDENT))
                .pb_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(body),
        )
        .into_any_element()
}

/// The last sentence of `text`, for a thinking block that streams.
fn last_sentence(text: &str) -> String {
    let text = text.trim_end();
    let cut = text
        .trim_end_matches(['.', '!', '?'])
        .rfind(['.', '!', '?', '\n'])
        .map_or(0, |at| at + 1);
    text.get(cut..).unwrap_or_default().trim().to_owned()
}

/// A notice: a centred line of small secondary text between two hairlines,
/// with its link under it. A long one wraps, centred, and leaves the rules
/// a stub either side. Only the column takes `min_w_0`: on the text inside
/// it a min-content probe would wrap it to nothing (`docs/gpui.md`).
pub(super) fn notice(column: &Column, id: &Id, notice: &Notice, cx: &App) -> AnyElement {
    let link = notice.action.clone().map(|label| {
        let key = id.key.clone();
        let act = column.actions.act.clone();
        let id = id.clone();
        div()
            .debug_selector(move || format!("notice-remedy-{key}"))
            .child(
                Button::new(frame::element_id("notice-remedy", &id))
                    .link()
                    .dense()
                    .label(label)
                    .when_some(act, |button, act| {
                        button.on_click(move |_, window, cx| act(&id, window, cx))
                    }),
            )
    });
    let key = id.key.clone();
    ruled(
        v_flex()
            .min_w_0()
            .items_center()
            .gap_1()
            .child(
                div()
                    .debug_selector(move || format!("notice-{key}"))
                    .text_center()
                    .child(notice.text.clone()),
            )
            .children(link),
        cx,
    )
}

/// A checkpoint: a notice line with Restore.
pub(super) fn checkpoint(
    column: &Column,
    id: &Id,
    checkpoint: &Checkpoint,
    cx: &App,
) -> AnyElement {
    let restore = column
        .actions
        .restore
        .clone()
        .filter(|_| checkpoint.can_restore)
        .map(|restore| {
            let id = id.clone();
            Button::new(frame::element_id("restore", &id))
                .link()
                .dense()
                .label(words::RESTORE)
                .on_click(move |_, window, cx| restore(&id, window, cx))
        });
    ruled(
        h_flex()
            .min_w_0()
            .gap_2()
            .child(checkpoint.label.clone())
            .children(restore),
        cx,
    )
}

/// `middle` between two hairlines, in small secondary text.
fn ruled(middle: Div, cx: &App) -> AnyElement {
    let rule = || {
        div()
            .flex_1()
            .min_w(px(NOTICE_RULE))
            .h(px(1.))
            .bg(cx.theme().border)
    };
    h_flex()
        .gap_3()
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(rule())
        .child(middle)
        .child(rule())
        .into_any_element()
}

/// A failure: the triangle, one sentence in body at the medium weight, a
/// second line on what happens next, and only the recoveries it earns. A
/// rate limit counts down. Announced as an alert.
pub(super) fn failure(column: &Column, id: &Id, failure: &Failure, cx: &App) -> AnyElement {
    let now = crate::clock::now_ms(cx);
    let countdown = failure
        .resets_at
        .map(|at| words::countdown(Duration::from_millis(at.saturating_sub(now))));
    let key = id.key.clone();
    h_flex()
        .id(frame::element_id("failure", id))
        .role(gpui::Role::Alert)
        .aria_label(failure.title.clone())
        .debug_selector(move || format!("failure-{key}"))
        .items_start()
        .gap_2()
        .text_body()
        .child(
            div()
                .pt(px(4.))
                .child(marks::mark(Shape::Failed, Tone::Failed, cx)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(div().min_w_0().child(failure.title.clone()))
                        .children(countdown.map(|left| frame::figure(left, cx))),
                )
                .children(
                    failure
                        .next
                        .clone()
                        .map(|next| div().text_color(cx.theme().muted_foreground).child(next)),
                )
                .children(
                    failure
                        .command
                        .clone()
                        .map(|command| command_chip(id, command, cx)),
                )
                .when(!failure.recoveries.is_empty(), |column_| {
                    column_.child(recoveries(column, id, &failure.recoveries).pt_1())
                }),
        )
        .into_any_element()
}

/// A command to run, as inline code on the sunken step with its Copy at
/// the end.
fn command_chip(id: &Id, command: SharedString, cx: &App) -> AnyElement {
    let chip = h_flex()
        .flex_none()
        .max_w_full()
        .gap_1()
        .pl_2()
        .pr_1()
        .rounded_md()
        .bg(cx.theme().muted)
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .text_color(cx.theme().foreground)
                .child(command.clone()),
        )
        .child(
            gpui_component::clipboard::Clipboard::new(frame::element_id("failure-copy", id))
                .value(command),
        );
    // In a row of its own, so the column's stretch doesn't widen the chip.
    h_flex().child(chip).into_any_element()
}

/// The line under a prompt that wasn't sent: why, and the buttons that get
/// it out again. The reason wraps, and the buttons drop under it when the
/// row is too narrow for both.
pub(super) fn not_sent(
    column: &Column,
    id: &Id,
    reason: &SharedString,
    recoveries_of: &[Recovery],
    cx: &App,
) -> AnyElement {
    let key = id.key.clone();
    let danger = cx.theme().danger;
    h_flex()
        .debug_selector(move || format!("not-sent-{key}"))
        .max_w(px(super::READING_WIDTH * 0.8))
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .gap_y_1()
        .px_3()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(danger.opacity(0.3))
        .bg(danger.opacity(0.06))
        .text_body()
        .child(marks::mark(Shape::Failed, Tone::Failed, cx))
        .child(
            div()
                .flex_grow_1()
                .min_w(px(120.))
                .text_color(cx.theme().foreground)
                .child(reason.clone()),
        )
        .child(recoveries(column, id, recoveries_of).flex_none())
        .into_any_element()
}

/// Recovery buttons, small, handed to the app's `recover` callback.
fn recoveries(column: &Column, id: &Id, recoveries: &[Recovery]) -> Div {
    h_flex()
        .flex_wrap()
        .gap_2()
        .children(recoveries.iter().map(|recovery| {
            let button = Button::new(SharedString::from(format!(
                "recover-{}-{}",
                id.key, recovery.id
            )))
            .dense()
            .label(recovery.label.clone())
            .disabled(recovery.disabled);
            let button = match recovery.style {
                ChoiceStyle::Primary => button.primary(),
                ChoiceStyle::Outline => button.outline(),
                ChoiceStyle::Ghost => button.ghost(),
            };
            let button = match recovery.tooltip.clone() {
                Some(tooltip) => button.tip(tooltip),
                None => button,
            };
            let recover = column.actions.recover.clone();
            if !recovery.menu.is_empty() {
                return menu(button, id, &recovery.menu, recover).into_any_element();
            }
            match recover {
                Some(recover) => {
                    let (id, choice) = (id.clone(), recovery.id.clone());
                    button
                        .on_click(move |_, window, cx| recover(&id, &choice, window, cx))
                        .into_any_element()
                }
                None => button.into_any_element(),
            }
        }))
}

/// `button`, which opens `choices` as a menu, the one in force checked,
/// each with its detail under it as Settings' pickers set theirs; each
/// choice goes to `recover`.
fn menu(
    button: Button,
    id: &Id,
    choices: &[MenuChoice],
    recover: Option<OnChoice>,
) -> impl IntoElement {
    let (id, choices) = (id.clone(), choices.to_vec());
    button
        .probe("recovery-menu")
        .dropdown_caret(true)
        .dropdown_menu(move |menu, window, cx| {
            let detailed = choices.iter().any(|choice| choice.detail.is_some());
            let width = px(pick::MENU_WIDTH);
            let menu = if detailed {
                menu.min_w(width).max_w(width)
            } else {
                menu
            };
            choices
                .iter()
                .fold(Menu::new(), |rows, choice| {
                    let (id, picked, recover) = (id.clone(), choice.id.clone(), recover.clone());
                    let pick = move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        if let Some(recover) = &recover {
                            recover(&id, &picked, window, cx);
                        }
                    };
                    match &choice.detail {
                        Some(detail) => rows.tall_item(
                            pick::choice(
                                pick::MENU_WIDTH,
                                choice.label.clone(),
                                detail.clone(),
                                choice.checked,
                                false,
                            )
                            .on_click(pick),
                            pick::choice_extra(pick::MENU_WIDTH, 0., detail),
                        ),
                        None => rows.row(
                            Row::new(choice.label.clone())
                                .checked(choice.checked)
                                .on_click(pick),
                        ),
                    }
                })
                .build(menu, window, cx)
        })
}
