//! The pieces every Settings pane is built from: a section with its title,
//! a bordered group of rows, a row, a note, a status and key caps. The
//! Automation editor builds its form from the same section, group, row,
//! note and alert, so the two read alike.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, Entity, FontWeight, Hsla, IntoElement, ParentElement as _, SharedString,
    Styled as _, StyledText, TextRun, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::diagnostics::status::{Status, Tone};
use crate::model::status::Connection;
use crate::state::app::NOT_CONNECTED;
use crate::state::loading::Loading;
use crate::ui::parts::muted;

/// A key cap's height.
const CAP_HEIGHT: f32 = 20.;

/// How wide a status dot is.
const DOT_SIZE: f32 = 7.;

/// The space between a status dot and its word.
const DOT_GAP: f32 = 8.;

/// How wide a fact's label column is.
const FACT_LABEL_WIDTH: f32 = 150.;

/// A section: its title and an optional line under it, over `body`.
pub(crate) fn section(
    title: &'static str,
    line: Option<&'static str>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .children(line.map(|line| note(line, cx))),
        )
        .child(body)
}

/// Rows in a rounded box, a hairline between each two.
pub(crate) fn group(rows: Vec<AnyElement>, cx: &App) -> Div {
    v_flex()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .children(rows.into_iter().enumerate().map(|(index, row)| {
            div()
                .when(index > 0, |row| {
                    row.border_t_1().border_color(cx.theme().border)
                })
                .child(row)
        }))
}

/// A row: its label and optional description on the left, `control` on
/// the right, and `below` under both.
pub(crate) fn row(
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
pub(crate) fn dimmable_row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
    enabled: bool,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap_1p5()
        .px_3()
        .py_2p5()
        .child(
            h_flex()
                .gap_4()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .when(!enabled, |label| {
                                    label.text_color(cx.theme().muted_foreground)
                                })
                                .child(label.into()),
                        )
                        .children(description.map(|description| note(description, cx))),
                )
                .child(control),
        )
        .children(below)
        .into_any_element()
}

/// A fact: its label in a column on the left and its value beside it,
/// wrapping, for Diagnostics and About.
pub(super) fn fact(
    label: impl Into<SharedString>,
    value: impl IntoElement,
    cx: &App,
) -> AnyElement {
    h_flex()
        .items_start()
        .gap_4()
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
        .child(div().flex_1().min_w_0().text_sm().child(value))
        .into_any_element()
}

/// Text in the code font, for paths and commands.
pub(super) fn code(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_xs()
        .child(text.into())
}

/// A message in `color` over the groups, such as the daemon refusing a
/// change.
pub(crate) fn alert(
    icon: IconName,
    color: Hsla,
    text: impl Into<SharedString>,
    cx: &App,
) -> AnyElement {
    alert_of(icon, color, text.into(), cx)
}

/// An [`alert`] whose body is `body`, such as text with code in it.
pub(crate) fn alert_of(
    icon: IconName,
    color: Hsla,
    body: impl IntoElement,
    cx: &App,
) -> AnyElement {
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
pub(crate) fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// A [`note`] with each `backticked` part, a command or a path, in the code
/// font, inline with the words around it.
pub(crate) fn note_with_code(text: &str, cx: &App) -> Div {
    let color = cx.theme().muted_foreground;
    div()
        .text_xs()
        .text_color(color)
        .child(with_code(text, color, cx))
}

/// `text` in `color`, each `backticked` part in the code font.
pub(crate) fn with_code(text: &str, color: Hsla, cx: &App) -> StyledText {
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
pub(crate) fn chips(items: &[String], cx: &App) -> Div {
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

/// A status: a dot in its tone's colour and its word, with the reason, if
/// any, on a muted line under the word.
pub(super) fn status(status: &Status, cx: &App) -> AnyElement {
    let color = match status.tone {
        Tone::Good => cx.theme().success,
        Tone::Warning => cx.theme().warning,
        Tone::Muted => cx.theme().muted_foreground,
    };
    v_flex()
        .gap_0p5()
        .child(
            h_flex()
                .gap(px(DOT_GAP))
                .child(
                    div()
                        .size(px(DOT_SIZE))
                        .flex_none()
                        .rounded_full()
                        .bg(color),
                )
                .child(status.word.clone()),
        )
        .children(
            status
                .reason
                .clone()
                .map(|reason| note(reason, cx).pl(px(DOT_SIZE + DOT_GAP))),
        )
        .into_any_element()
}

/// One cap per key, as on the keyboard: `[Ctrl] [Shift] [N]`.
pub(super) fn key_caps(caps: Vec<String>, cx: &App) -> Div {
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
pub(super) fn caps_of_trigger(keys: &str) -> Vec<String> {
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

/// What a pane says while its model has nothing to show yet.
pub(crate) struct Waiting {
    /// The id of the button that loads again.
    pub(crate) retry: &'static str,
    /// What failed, before the reason.
    pub(crate) failed: &'static str,
    /// What is happening while it loads.
    pub(crate) loading: &'static str,
}

/// What a pane shows while `model` has nothing to show yet: that Concierge
/// isn't connected, why loading failed with a way to try again, or that it
/// is still loading.
pub(crate) fn waiting<M: Loading>(model: &Entity<M>, words: &Waiting, cx: &App) -> AnyElement {
    let read = model.read(cx);
    if *read.app().read(cx).connection() != Connection::Ready {
        return muted(NOT_CONNECTED, cx).into_any_element();
    }
    let Some(failed) = read.load_failed() else {
        return muted(words.loading, cx).into_any_element();
    };
    let model = model.clone();
    let retry = Button::new(words.retry)
        .small()
        .outline()
        .label("Try again")
        .on_click(move |_, _, cx| model.update(cx, M::load));
    v_flex()
        .gap_3()
        .child(alert(
            IconName::CircleAlert,
            cx.theme().danger,
            format!("{}: {failed}", words.failed),
            cx,
        ))
        .child(div().child(retry))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::caps_of_trigger;

    #[test]
    fn a_desktops_trigger_splits_into_caps() {
        assert_eq!(caps_of_trigger("Ctrl+Alt+Space"), ["Ctrl", "Alt", "Space"]);
        assert_eq!(caps_of_trigger("Meta+ +"), ["Meta"]);
        assert_eq!(caps_of_trigger("F12"), ["F12"]);
        assert_eq!(caps_of_trigger("⌃⌥Space"), ["⌃", "⌥", "Space"]);
        assert_eq!(caps_of_trigger("⌘⇧S"), ["⌘", "⇧", "S"]);
        assert_eq!(caps_of_trigger(""), Vec::<String>::new());
    }
}
