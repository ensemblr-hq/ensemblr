//! The pieces every Settings pane is built from: a section with its title,
//! a bordered group of rows, a row, a note and key caps.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

/// A key cap's height.
const CAP_HEIGHT: f32 = 20.;

/// How wide a fact's label column is.
const FACT_LABEL_WIDTH: f32 = 150.;

/// A section: its title and an optional line under it, over `body`.
pub(super) fn section(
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
pub(super) fn group(rows: Vec<AnyElement>, cx: &App) -> Div {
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
pub(super) fn row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    below: Option<AnyElement>,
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
pub(super) fn alert(
    icon: IconName,
    color: Hsla,
    text: impl Into<SharedString>,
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
        .child(div().flex_1().min_w_0().child(text.into()))
        .into_any_element()
}

/// A line of small muted text.
pub(super) fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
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
/// such as "Ctrl+Alt+Space". A description without `+` is one cap.
pub(super) fn caps_of_trigger(keys: &str) -> Vec<String> {
    keys.split('+')
        .map(str::trim)
        .filter(|cap| !cap.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::caps_of_trigger;

    #[test]
    fn a_desktops_trigger_splits_into_caps() {
        assert_eq!(caps_of_trigger("Ctrl+Alt+Space"), ["Ctrl", "Alt", "Space"]);
        assert_eq!(caps_of_trigger("Meta+ +"), ["Meta"]);
        assert_eq!(caps_of_trigger("F12"), ["F12"]);
        assert_eq!(caps_of_trigger(""), Vec::<String>::new());
    }
}
