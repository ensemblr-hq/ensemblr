//! The pieces every Settings pane is built from (phase 15): a section with
//! its title, a bordered group of rows, a row that puts its control under
//! its label when the pane is narrow, a fact, code, an alert, a note, chips
//! and key caps; and, in [`choices`], radios and a picker. They are
//! Concierge's own (`concierge-app`'s `ui/settings/{parts,choices}.rs`),
//! moved here with their bodies unchanged so both apps' Settings read
//! alike (ADR 0116); Concierge's Harness section, status dot and loading
//! state stay in Concierge.

pub mod choices;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, StyledText, TextRun, div, px, rems,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

/// A key cap's height.
const CAP_HEIGHT: f32 = 20.;

/// The size of a note and a row's description, in rems: a step above
/// `text_xs`, which at the 15 px UI size read at 11 px.
const NOTE_SIZE: f32 = 0.8125;

/// How wide a fact's label column is.
const FACT_LABEL_WIDTH: f32 = 150.;

/// The least room a row keeps for its words beside what goes with them: a
/// row's label beside its control, a fact's value beside its label. With
/// less, the control or the value goes on a line of its own rather than
/// squeeze the words into a sliver a letter wide.
const WORDS_ROOM: f32 = 160.;

/// A section: its title and an optional line under it, over `body`.
pub fn section(
    title: &'static str,
    line: Option<&'static str>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    headed(div().child(title), line, body, cx)
}

fn headed(title: Div, line: Option<&'static str>, body: impl IntoElement, cx: &App) -> Div {
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .child(title.text_base().font_weight(FontWeight::SEMIBOLD))
                .children(line.map(|line| note(line, cx))),
        )
        .child(body)
}

/// Rows in a rounded box, a hairline between each two.
pub fn group(rows: Vec<AnyElement>, cx: &App) -> Div {
    rules(rows, cx)
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
}

/// Rows with a hairline between each two and no box: a [`group`]'s rows
/// for a box that scrolls, which draws the box itself so its edges stay
/// put while the rows move.
pub fn rules(rows: Vec<AnyElement>, cx: &App) -> Div {
    v_flex().children(rows.into_iter().enumerate().map(|(index, row)| {
        div()
            .when(index > 0, |row| {
                row.border_t_1().border_color(cx.theme().border)
            })
            .child(row)
    }))
}

/// A row: its label and optional description on the left, `control` on
/// the right, and `below` under both. In a pane too narrow for both side
/// by side, `control` goes under the label.
pub fn row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    dimmable_row(label, description, control, below, true, cx)
}

/// A [`row`] whose label is muted when it isn't `enabled`, so a control
/// that can't be used doesn't read as one that can.
pub fn dimmable_row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    enabled: bool,
    cx: &App,
) -> AnyElement {
    let label = div()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .when(!enabled, |label| {
            label.text_color(cx.theme().muted_foreground)
        })
        .child(label.into());
    row_of(label, description, control, below, cx)
}

/// A [`row`] whose label is one line, cut short with an ellipsis rather
/// than broken mid-word: an Account's address, which has no spaces to wrap
/// at.
pub fn one_line_row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let label = div()
        .truncate()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(label.into());
    row_of(label, description, control, below, cx)
}

/// A row whose label is `label`, as [`row`] lays it out.
fn row_of(
    label: Div,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap_1p5()
        .px_3()
        .py_3()
        .child(
            h_flex()
                .flex_wrap()
                .gap_x_4()
                .gap_y_1p5()
                .child(
                    v_flex()
                        .debug_selector(|| "row-words".to_owned())
                        .flex_grow_1()
                        .flex_basis(px(WORDS_ROOM))
                        .min_w_0()
                        .gap_1()
                        .child(label)
                        .children(description.map(|description| note(description, cx))),
                )
                .child(control),
        )
        .children(below)
        .into_any_element()
}

/// A fact: its label in a column on the left and its value beside it,
/// wrapping, for Diagnostics and About. In a pane too narrow for both side
/// by side, the value goes under the label.
pub fn fact(label: impl Into<SharedString>, value: impl IntoElement, cx: &App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .items_start()
        .gap_x_4()
        .gap_y_0p5()
        .px_3()
        .py_2()
        .child(
            div()
                .w(px(FACT_LABEL_WIDTH))
                .flex_none()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(label.into()),
        )
        .child(
            div()
                .flex_grow_1()
                .flex_basis(px(WORDS_ROOM))
                .min_w_0()
                .text_sm()
                .child(value),
        )
        .into_any_element()
}

/// Text in the code font, for paths and commands.
pub fn code(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_xs()
        .child(text.into())
}

/// A message in `color` over the groups, such as the daemon refusing a
/// change.
pub fn alert(icon: IconName, color: Hsla, text: impl Into<SharedString>, cx: &App) -> AnyElement {
    alert_of(icon, color, text.into(), cx)
}

/// An [`alert`] whose body is `body`, such as text with code in it.
pub fn alert_of(icon: IconName, color: Hsla, body: impl IntoElement, cx: &App) -> AnyElement {
    h_flex()
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(color.opacity(0.28))
        .bg(color.opacity(0.08))
        .text_sm()
        .text_color(cx.theme().foreground)
        .child(
            div()
                .pt_0p5()
                .child(Icon::new(icon).small().text_color(color)),
        )
        .child(div().flex_1().min_w_0().child(body))
        .into_any_element()
}

/// A line of small muted text.
pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(rems(NOTE_SIZE))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// A [`note`] with each `backticked` part, a command or a path, in the code
/// font, inline with the words around it.
pub fn note_with_code(text: &str, cx: &App) -> Div {
    let color = cx.theme().muted_foreground;
    div()
        .text_size(rems(NOTE_SIZE))
        .text_color(color)
        .child(with_code(text, color, cx))
}

/// `text` in `color`, each `backticked` part in the code font.
pub fn with_code(text: &str, color: Hsla, cx: &App) -> StyledText {
    let theme = cx.theme();
    let mut plain = String::with_capacity(text.len());
    let mut runs = Vec::new();
    for (index, part) in text.split('`').enumerate() {
        if part.is_empty() {
            continue;
        }
        let family = if index % 2 == 1 {
            theme.mono_font_family.clone()
        } else {
            theme.font_family.clone()
        };
        plain.push_str(part);
        runs.push(TextRun {
            len: part.len(),
            font: gpui::font(family),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        });
    }
    StyledText::new(plain).with_runs(runs)
}

/// Hosts or paths as small code-font chips that wrap, for a list read at a
/// glance rather than row by row.
pub fn chips(items: &[String], cx: &App) -> Div {
    h_flex()
        .flex_wrap()
        .gap_1p5()
        .children(items.iter().map(|item| {
            div()
                .px_1p5()
                .py_0p5()
                .rounded(cx.theme().radius * 0.5)
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary)
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .text_color(cx.theme().secondary_foreground)
                .child(item.clone())
        }))
}

/// One cap per key, as on the keyboard: `[Ctrl] [Shift] [N]`.
pub fn key_caps(caps: Vec<String>, cx: &App) -> Div {
    h_flex().gap_1().children(caps.into_iter().map(|cap| {
        h_flex()
            .h(px(CAP_HEIGHT))
            .min_w(px(CAP_HEIGHT))
            .px_1p5()
            .justify_center()
            .rounded(cx.theme().radius * 0.5)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().secondary_foreground)
            .child(cap)
    }))
}

/// The caps of a global shortcut's keys as the desktop describes them,
/// such as "Ctrl+Alt+Space", or as macOS writes them, its modifier symbols
/// run together: "⌃⌥Space". Any other description is one cap.
pub fn caps_of_trigger(keys: &str) -> Vec<String> {
    if !keys.contains('+') {
        let key = keys.trim_start_matches(MAC_MODIFIERS);
        let modifiers = keys
            .chars()
            .take_while(|symbol| MAC_MODIFIERS.contains(symbol))
            .map(String::from);
        return modifiers
            .chain((!key.trim().is_empty()).then(|| key.trim().to_owned()))
            .collect();
    }
    keys.split('+')
        .map(str::trim)
        .filter(|cap| !cap.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The symbols macOS writes modifier keys with.
const MAC_MODIFIERS: [char; 4] = ['⌃', '⌥', '⇧', '⌘'];
