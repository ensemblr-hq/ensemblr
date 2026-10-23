//! The pieces every Settings pane is built from: a section with its title,
//! a bordered group of rows, a row, a note, a status and key caps. The
//! Automation editor builds its form from the same section, group, row,
//! note and alert, so the two read alike.

use concierge_core::Harness;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, Entity, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, StyledText, TextRun, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::diagnostics::status::{Status, Tone};
use crate::model::status::Connection;
use crate::state::app::NOT_CONNECTED;
use crate::state::loading::Loading;
use crate::ui::harness_mark::harness_mark;
use crate::ui::parts::muted;

/// A key cap's height.
const CAP_HEIGHT: f32 = 20.;

/// How wide a status dot is.
const DOT_SIZE: f32 = 7.;

/// The space between a status dot and its word.
const DOT_GAP: f32 = 8.;

/// How wide a fact's label column is.
const FACT_LABEL_WIDTH: f32 = 150.;

/// The least room a row keeps for its words beside what goes with them: a
/// row's label beside its control, a fact's value beside its label. With
/// less, the control or the value goes on a line of its own rather than
/// squeeze the words into a sliver a letter wide.
const WORDS_ROOM: f32 = 160.;

/// A section: its title and an optional line under it, over `body`.
pub(crate) fn section(
    title: &'static str,
    line: Option<&'static str>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    headed(div().child(title), line, body, cx)
}

/// One Harness's section: its mark before its name, as Skills shows a
/// Harness, then an optional line, over `body`.
pub(crate) fn harness_section(
    harness: Harness,
    line: Option<&'static str>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    let title = h_flex()
        .gap_1p5()
        .child(harness_mark(harness).small())
        .child(harness.to_string());
    headed(title, line, body, cx)
}

fn headed(title: Div, line: Option<&'static str>, body: impl IntoElement, cx: &App) -> Div {
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_0p5()
                .child(title.text_sm().font_weight(FontWeight::SEMIBOLD))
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
/// the right, and `below` under both. In a pane too narrow for both side
/// by side, `control` goes under the label.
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
pub(crate) fn one_line_row(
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
        .py_2p5()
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
                        .gap_0p5()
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
pub(super) fn fact(
    label: impl Into<SharedString>,
    value: impl IntoElement,
    cx: &App,
) -> AnyElement {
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
    use gpui::{
        AnyElement, Bounds, Context, InteractiveElement as _, IntoElement, ParentElement as _,
        Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px, size,
    };

    use super::{WORDS_ROOM, caps_of_trigger, group, row};

    /// A Settings pane `width` wide holding one row, its control a field
    /// as wide as Account's.
    struct Pane {
        width: f32,
    }

    impl Render for Pane {
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            let field: AnyElement = div()
                .debug_selector(|| "row-field".to_owned())
                .w(px(300.))
                .max_w_full()
                .h(px(24.))
                .into_any_element();
            div().w(px(self.width)).child(group(
                vec![row(
                    "Code",
                    Some("Six digits, from the email.".into()),
                    field,
                    None,
                    cx,
                )],
                cx,
            ))
        }
    }

    /// Where the row's words and its field were drawn, in a pane `width`
    /// wide.
    fn drawn(width: f32, cx: &mut TestAppContext) -> (Bounds<Pixels>, Bounds<Pixels>) {
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pane { width });
        cx.simulate_resize(size(px(1200.), px(800.)));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        (
            cx.debug_bounds("row-words").unwrap(),
            cx.debug_bounds("row-field").unwrap(),
        )
    }

    #[gpui::test]
    fn a_narrow_row_puts_its_control_under_its_label_rather_than_squeeze_it(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let (words, field) = drawn(700., cx);
        assert!(field.left() >= words.right(), "wide: {words:?} {field:?}");
        assert!(field.top() < words.bottom(), "wide: {words:?} {field:?}");

        let (words, field) = drawn(260., cx);
        // The label keeps the row's width, not a sliver a letter wide.
        assert!(words.size.width >= px(WORDS_ROOM), "narrow: {words:?}");
        assert!(field.top() >= words.bottom(), "narrow: {words:?} {field:?}");
        // The field gives way to the pane rather than run past it.
        assert!(field.right() <= px(260.), "narrow: {field:?}");
    }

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
