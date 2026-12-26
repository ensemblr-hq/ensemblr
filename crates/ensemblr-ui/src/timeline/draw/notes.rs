//! The column's quieter entries: thinking, a notice between two hairlines,
//! a failure with only the recoveries it earns, and the line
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
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use super::{Column, frame, text};
use crate::menu::{Menu, Row};
use crate::parts::Dense as _;
use crate::settings_parts::choices as pick;
use crate::status_mark::{self as marks, Shape, Tone};
use crate::timeline::actions::OnChoice;
use crate::timeline::actions::TextPart;
use crate::timeline::model::{
    ChoiceStyle, ContinueSwitch, Detail, Failure, Id, MenuChoice, Notice, Recovery, SLOT_ID,
    Thinking,
};

/// The choice id the Continue at reset switch hands to `recover` when it
/// is turned on.
pub const CONTINUE_AT_RESET_ON: &str = "continue-at-reset-on";

/// The choice id the Continue at reset switch hands to `recover` when it
/// is turned off.
pub const CONTINUE_AT_RESET_OFF: &str = "continue-at-reset-off";
use crate::timeline::words;
use crate::type_ramp::TypeRamp as _;

/// The shortest a notice's hairlines get beside a notice that wraps.
const NOTICE_RULE: f32 = 24.;

/// Thinking: one line, "Thought for 12s", that opens to its text in
/// secondary, indented to the label. While it streams, its last
/// sentence. One with no text to open to ([`Thinking::opens`]) is the line
/// alone.
pub(super) fn thinking(column: &Column, id: &Id, thinking: &Thinking, cx: &mut App) -> AnyElement {
    let label: SharedString = if thinking.streaming {
        last_sentence(&thinking.text).into()
    } else {
        words::thought_for(thinking.took).into()
    };
    let opens = thinking.opens();
    let key = id.key.clone();
    let line = frame::line("thinking", id, cx)
        .debug_selector(move || format!("thinking-{key}"))
        .child(frame::icon(frame::Drawn::Brain, cx))
        .child(div().flex_1().min_w_0().truncate().child(label))
        // No spinner of its own: the working row below says Thinking. The
        // chevron's place is kept, so the line ends where the others do.
        .when(!opens, |line| line.child(frame::chevron_slot()))
        .when(opens, |line| line.child(frame::chevron(thinking.open, cx)));
    let line = if opens {
        frame::toggles(line, column, id, cx).into_any_element()
    } else {
        line.into_any_element()
    };
    if !thinking.open || !opens {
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

/// The last sentence of `text`, for a thinking block that streams. A mark
/// ends a sentence only when a blank follows it, so "main.rs" and "v1.2" stay
/// whole. Returns that sentence, trimmed.
fn last_sentence(text: &str) -> String {
    let text = text.trim_end();
    let body = text.trim_end_matches(['.', '!', '?']);
    let cut = body
        .char_indices()
        .rev()
        .find(|&(at, c)| {
            c == '\n'
                || matches!(c, '.' | '!' | '?')
                    && body
                        .get(at + 1..)
                        .is_some_and(|rest| rest.starts_with(char::is_whitespace))
        })
        .map_or(0, |(at, _)| at + 1);
    text.get(cut..).unwrap_or_default().trim().to_owned()
}

/// A notice: a centred line of small secondary text between two hairlines,
/// with its secondary button and Details on one centred line under it. A long one wraps, centred, and leaves the rules
/// a stub either side. Only the column takes `min_w_0`: on the text inside
/// it a min-content probe would wrap it to nothing (`docs/gpui.md`).
pub(super) fn notice(column: &Column, id: &Id, notice: &Notice, cx: &App) -> AnyElement {
    let link = notice.action.clone().map(|label| {
        let key = id.key.clone();
        let act = column.actions.act.clone();
        let id = id.clone();
        let paused = recovery_paused(column, &id, None, cx);
        div()
            .debug_selector(move || format!("notice-remedy-{key}"))
            .child(
                Button::new(frame::element_id("notice-remedy", &id))
                    .outline()
                    .dense()
                    .label(label)
                    .disabled(paused)
                    .when(paused, |button| {
                        button.tip(crate::updates::send_paused_label())
                    })
                    .when_some(act, |button, act| {
                        button.on_click(move |_, window, cx| act(&id, window, cx))
                    }),
            )
    });
    let key = id.key.clone();
    let below = link.is_some() || notice.detail.is_some();
    let title = ruled(
        v_flex().min_w_0().items_center().child(
            div()
                .debug_selector(move || format!("notice-{key}"))
                .text_center()
                .child(notice.text.clone()),
        ),
        cx,
    );
    v_flex()
        .min_w_0()
        .gap_1()
        .child(title)
        .when(below, |rows| {
            rows.child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap_x_4()
                    .children(link)
                    .children(
                        notice
                            .detail
                            .as_ref()
                            .map(|detail| disclosure_link(column, id, detail, cx)),
                    ),
            )
            .children(
                notice
                    .detail
                    .as_ref()
                    .filter(|detail| detail.open)
                    .map(|detail| disclosure_body(id, detail, cx)),
            )
        })
        .into_any_element()
}

/// A "Details" disclosure: its link with the chevron, and once open the
/// Harness's words in an output box with the HTTP status on a line of its
/// own. The link toggles the line, as every opening line does.
fn disclosure(column: &Column, id: &Id, detail: &Detail, cx: &App) -> AnyElement {
    let key = id.key.clone();
    v_flex()
        .w_full()
        .min_w_0()
        .items_start()
        .gap_2()
        .debug_selector(move || format!("details-{key}"))
        .child(disclosure_link(column, id, detail, cx))
        .when(detail.open, |rows| {
            rows.child(disclosure_body(id, detail, cx))
        })
        .into_any_element()
}

/// The Details link of the line `id` in `column`: the shared chevron and
/// secondary text, which toggles it, as `detail` says it stands. The shared
/// disclosure reads the theme through `cx`. Returns it.
fn disclosure_link(column: &Column, id: &Id, detail: &Detail, cx: &App) -> AnyElement {
    let toggle = column.actions.toggle.clone();
    crate::settings_parts::disclosure(
        frame::element_id("failure-details", id),
        detail.open,
        detail.label.clone(),
        cx,
    )
    .when_some(toggle, |button, toggle| {
        let id = id.clone();
        button.on_click(move |_, window, cx| toggle(&id, window, cx))
    })
    .into_any_element()
}

/// What an open disclosure shows: the Harness's words in an output box and
/// the HTTP status on a line of its own under it.
fn disclosure_body(id: &Id, detail: &Detail, cx: &App) -> AnyElement {
    v_flex()
        .w_full()
        .gap_1()
        .child(crate::parts::output_box(
            frame::element_id("failure-output", id),
            detail.text.clone(),
            "",
            cx,
        ))
        .children(
            detail
                .status
                .clone()
                .map(|status| frame::figure(status, cx)),
        )
        .into_any_element()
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
pub(super) fn failure(column: &Column, id: &Id, failure: &Failure, cx: &mut App) -> AnyElement {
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
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().foreground)
                        .child(failure.title.clone()),
                )
                .children(countdown.map(|left| {
                    let line = match &failure.armed {
                        Some(armed) => format!("{} \u{b7} {armed}", words::resets_in(&left)),
                        None => words::resets_in(&left),
                    };
                    frame::figure(line, cx)
                }))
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
                .children(
                    failure
                        .detail
                        .as_ref()
                        .map(|detail| disclosure(column, id, detail, cx)),
                )
                .when(
                    !failure.recoveries.is_empty() || failure.switch.is_some(),
                    |column_| column_.child(actions_row(column, id, failure, cx)),
                ),
        )
        .into_any_element()
}

/// The recovery buttons and, on a rate limit with a known reset, the
/// Continue at reset switch beside them, with the daemon's refusal under.
fn actions_row(column: &Column, id: &Id, failure: &Failure, cx: &mut App) -> Div {
    let refused = failure
        .switch
        .as_ref()
        .and_then(|switch| switch.refused.clone());
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_x_3()
                .gap_y_1()
                .child(recoveries(column, id, &failure.recoveries, cx))
                .children(
                    failure
                        .switch
                        .as_ref()
                        .map(|switch| continue_switch(column, id, switch)),
                ),
        )
        .children(refused.map(|why| div().text_color(cx.theme().danger).child(why)))
}

/// The Continue at reset switch: its press goes to `recover` as
/// [`CONTINUE_AT_RESET_ON`] or [`CONTINUE_AT_RESET_OFF`].
fn continue_switch(column: &Column, id: &Id, switch: &ContinueSwitch) -> AnyElement {
    let recover = column.actions.recover.clone();
    let key = id.key.clone();
    let id = id.clone();
    div()
        .id(frame::element_id("continue-at-reset-tip", &id))
        .debug_selector(move || format!("continue-at-reset-{key}"))
        .tip(switch.tooltip.clone())
        .child(
            Switch::new(frame::element_id("continue-at-reset", &id))
                .checked(switch.on)
                .label(switch.label.clone())
                .when_some(recover, |toggle, recover| {
                    toggle.on_click(move |on: &bool, window, cx| {
                        let choice = SharedString::from(if *on {
                            CONTINUE_AT_RESET_ON
                        } else {
                            CONTINUE_AT_RESET_OFF
                        });
                        recover(&id, &choice, window, cx);
                    })
                }),
        )
        .into_any_element()
}

/// A command to run, as the shared chip with its Copy.
fn command_chip(id: &Id, command: SharedString, cx: &App) -> AnyElement {
    crate::parts::command_chip(frame::element_id("failure-copy", id), command, cx)
}

/// The line under a prompt that wasn't sent: why, and the buttons that get
/// it out again. The reason wraps, and the buttons drop under it when the
/// row is too narrow for both.
pub(super) fn not_sent(
    column: &Column,
    id: &Id,
    reason: &SharedString,
    recoveries_of: &[Recovery],
    cx: &mut App,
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
        .child(recoveries(column, id, recoveries_of, cx).flex_none())
        .into_any_element()
}

/// The line under a prompt that wasn't sent while another block on screen
/// says why: `note` in small secondary text with the recovery buttons beside
/// it, on no fill.
pub(super) fn unsent(
    column: &Column,
    id: &Id,
    note: &SharedString,
    recoveries_of: &[Recovery],
    cx: &mut App,
) -> AnyElement {
    let key = id.key.clone();
    let muted = cx.theme().muted_foreground;
    h_flex()
        .debug_selector(move || format!("not-sent-{key}"))
        .flex_wrap()
        .items_center()
        .justify_end()
        .gap_x_2()
        .gap_y_1()
        .text_small()
        .text_color(muted)
        .child(note.clone())
        .child(recoveries(column, id, recoveries_of, cx).flex_none())
        .into_any_element()
}

/// Recovery buttons, small, handed to the app's `recover` callback.
fn recoveries(column: &Column, id: &Id, recoveries: &[Recovery], cx: &mut App) -> Div {
    h_flex()
        .flex_wrap()
        .items_end()
        .gap_2()
        .children(recoveries.iter().map(|recovery| {
            if recovery.id == SLOT_ID
                && let Some(slot) = column.actions.slot.clone()
            {
                return slot(id, cx);
            }
            let paused = recovery_paused(column, id, Some(recovery.id.as_ref()), cx);
            let button = Button::new(SharedString::from(format!(
                "recover-{}-{}",
                id.key, recovery.id
            )))
            .dense()
            .label(recovery.label.clone())
            .disabled(recovery.disabled || paused);
            let button = match recovery.style {
                ChoiceStyle::Primary => button.primary(),
                ChoiceStyle::Outline => button.outline(),
                ChoiceStyle::Ghost => button.ghost(),
            };
            let tooltip = if paused {
                Some(crate::updates::send_paused_label().into())
            } else {
                recovery.tooltip.clone()
            };
            let button = match tooltip {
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

/// Checks whether this notice action or recovery choice can currently send.
fn recovery_paused(column: &Column, id: &Id, choice: Option<&str>, cx: &App) -> bool {
    column
        .actions
        .recovery_paused
        .as_ref()
        .is_some_and(|paused| paused(id, choice, cx))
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

#[cfg(test)]
mod tests {
    use super::last_sentence;

    #[test]
    fn a_dot_inside_a_word_does_not_end_a_sentence() {
        assert_eq!(
            last_sentence("Look first. Now I will open main.rs"),
            "Now I will open main.rs"
        );
        assert_eq!(last_sentence("Bump to v1.2"), "Bump to v1.2");
        assert_eq!(last_sentence("One. Two."), "Two.");
        assert_eq!(last_sentence("One\nTwo"), "Two");
    }
}
