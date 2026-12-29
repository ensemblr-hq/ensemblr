//! How both apps print a terminal command, from loudest to quietest:
//!
//! 1. **Prose**: what and why, in the UI font. It never holds a command, a
//!    flag or a path in mono; it may name a program ("gh", "Claude Code").
//! 2. **Command box** ([`command_chip`]): a command the user can run
//!    themselves. Mono on the sunken fill, on a line of its own, with the
//!    Copy icon inside at its end. A lead-in ending in a colon sits above
//!    it ("Or run it in a terminal:"). It wraps, so no command is cut off
//!    before it is copied. Never a text "Copy" button beside it.
//! 3. **Code box** ([`code_chip`]): a short value the user types somewhere
//!    else, such as `gh`'s one-time code. The same box, larger, its Copy
//!    icon inside.
//! 4. **Output** ([`output_box`]): what a program printed. Mono, small,
//!    muted, scrolling past a fixed height, no Copy icon: a log, not
//!    something to run.
//!
//! A row that runs something has one line of prose under all its buttons,
//! saying where it happens without repeating the verb ("Opens Claude
//! Code's sign-in in your browser"). The main button says the action; a
//! second choice says only how it differs ("Use a Console account"), its
//! tooltip the rest, in words. The exact command shows only where the user
//! is to run it. `source_scan::hand_rolled_commands` fails a text "Copy
//! command" button and a hand-set mono face in the Fix views.
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ElementId, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement, Styled as _, div, px,
};
use gpui_component::clipboard::Clipboard;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::parts::{DENSE_CONTROL, sunken};
use crate::tooltip::{Tip, Tipped as _, no_break_after_hyphens};
use crate::type_ramp::TypeRamp as _;
use crate::words::msg;
use ensemblr_lang::Msg;
/// The tallest an [`output_box`] grows before it scrolls.
pub const OUTPUT_HEIGHT: f32 = 180.;
/// A command to run in a terminal: a command box, on a line of its own.
pub fn command_chip(
    id: impl Into<ElementId>,
    command: impl Into<SharedString>,
    cx: &App,
) -> gpui::AnyElement {
    chip(id.into(), command.into(), Chip::Command, cx)
}

/// A command to run in a terminal that may be long: a command box as wide as
/// its container, showing at most `lines` lines, ending in an ellipsis past
/// them, its text never broken after a hyphen ([`no_break_after_hyphens`]),
/// its Copy icon at the right edge. The icon copies `copy`, whole, not the
/// part shown.
///
/// # Arguments
/// * `id` - the box's element id; its Copy icon's is derived from it.
/// * `command` - the command as the box shows it.
/// * `copy` - the command exactly as the user would paste it.
/// * `lines` - how many lines the box shows before it cuts.
/// * `cx` - the app, for the theme.
///
/// Returns the box, on a line of its own.
pub fn command_chip_clamped(
    id: impl Into<ElementId>,
    command: impl Into<SharedString>,
    copy: impl Into<SharedString>,
    lines: usize,
    cx: &App,
) -> gpui::AnyElement {
    let command: SharedString = command.into();
    let shown = SharedString::from(no_break_after_hyphens(&command));
    let text = mono(&shown, cx)
        .flex_1()
        .py_1()
        .text_small()
        .line_clamp(lines)
        .text_ellipsis();
    boxed(
        id.into(),
        copy.into(),
        text,
        msg("ui-commands-copy-command"),
        Width::Full,
        cx,
    )
}

/// A short value to type elsewhere, such as `gh`'s `ABCD-1234`: a code
/// box, the command box's larger twin.
pub fn code_chip(
    id: impl Into<ElementId>,
    code: impl Into<SharedString>,
    cx: &App,
) -> gpui::AnyElement {
    chip(id.into(), code.into(), Chip::Code, cx)
}

/// Which box: a command, or a code.
#[derive(Clone, Copy)]
enum Chip {
    Command,
    Code,
}

/// `value` in its box, its text sized for `kind`.
fn chip(id: ElementId, value: SharedString, kind: Chip, cx: &App) -> gpui::AnyElement {
    let text = mono(&value, cx);
    let (text, tip) = match kind {
        Chip::Command => (text.py_1().text_small(), msg("ui-commands-copy-command")),
        Chip::Code => (
            text.text_heading().font_weight(FontWeight::SEMIBOLD),
            msg("ui-commands-copy-code"),
        ),
    };
    boxed(id, value, text, tip, Width::Content, cx)
}

/// `value` in the code face, as both boxes show it.
fn mono(value: &SharedString, cx: &App) -> gpui::Div {
    div()
        .min_w_0()
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(cx.theme().foreground)
        .child(value.clone())
}

/// How wide a box is.
#[derive(Clone, Copy)]
enum Width {
    /// As wide as its text and icon, up to its container.
    Content,
    /// As wide as its container.
    Full,
}

/// `text` and its Copy icon in one box on the sunken fill, `width` wide. The
/// icon stays beside the first line of a long text.
fn boxed(
    id: ElementId,
    value: SharedString,
    text: gpui::Div,
    tip: Msg,
    width: Width,
    cx: &App,
) -> gpui::AnyElement {
    let copy = Clipboard::new(id.clone())
        .value(value)
        .accessibility_label(tip.get());
    let chip = h_flex()
        .when(matches!(width, Width::Content), |chip| {
            chip.flex_none().max_w_full()
        })
        .when(matches!(width, Width::Full), gpui::Styled::w_full)
        .items_center()
        .gap_1()
        .pl_2()
        .pr_1()
        .rounded_md()
        .bg(fill(cx))
        .child(text)
        .child(
            div()
                .id(ElementId::from((id, "copy")))
                .flex_none()
                .self_start()
                .flex()
                .items_center()
                .justify_center()
                .h(px(DENSE_CONTROL))
                .min_w(px(DENSE_CONTROL))
                .child(copy)
                .tip(Tip::new(tip)),
        );
    h_flex().child(chip).into_any_element()
}
/// What a program printed: `lines` in mono, small and muted on the sunken
/// fill, scrolling past [`OUTPUT_HEIGHT`]. `empty` says what shows when
/// there are none.
pub fn output_box(
    id: impl Into<ElementId>,
    lines: impl IntoIterator<Item = String>,
    empty: &'static str,
    cx: &App,
) -> gpui::AnyElement {
    output_box_tracking(id, lines, empty, None, cx)
}

/// [`output_box`] whose scroll position `scroll` holds, so the caller can
/// open it at its end, where a program's last lines say how it ended.
pub fn output_box_tracking(
    id: impl Into<ElementId>,
    lines: impl IntoIterator<Item = String>,
    empty: &'static str,
    scroll: Option<&gpui::ScrollHandle>,
    cx: &App,
) -> gpui::AnyElement {
    let lines: Vec<String> = lines.into_iter().collect();
    v_flex()
        .id(id.into())
        .w_full()
        .max_h(px(OUTPUT_HEIGHT))
        .overflow_y_scroll()
        .when_some(scroll, StatefulInteractiveElement::track_scroll)
        .px_2()
        .py_1()
        .rounded_md()
        .bg(fill(cx))
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .when(lines.is_empty(), |column| column.child(empty))
        .children(lines.into_iter().map(|line| div().child(line)))
        .into_any_element()
}

/// How far a dark box's fill must sit from the page's lightness to be seen.
const PAGE_LIGHTNESS_GAP: f32 = 0.03;

/// The fill a command box and an output box sit on: the sunken step, and in
/// dark the surface the chat's code blocks draw on, so a box in a card
/// reads as the same kind of thing as a code block beside it. Where that
/// surface is within a hair of the page, as in the timeline, the box would vanish, so
/// it takes the `muted` step above the page.
fn fill(cx: &App) -> gpui::Hsla {
    let fill = match crate::theme::code_look().surface {
        Some((surface, _)) if cx.theme().is_dark() => surface,
        _ => sunken(cx),
    };
    if cx.theme().is_dark() && (fill.l - cx.theme().background.l).abs() < PAGE_LIGHTNESS_GAP {
        return cx.theme().muted;
    }
    fill
}

/// `command` as a place with room for one line shows it: a single line as it
/// is, and of several the first that is neither blank nor a `#` line,
/// followed by `…`. Lines are never joined, since a joined script can't
/// always be pasted back. The place shows the whole command in
/// [`Tip::code`].
#[must_use]
pub fn one_line(command: &str) -> String {
    let lines: Vec<&str> = command
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let Some(shown) = lines
        .iter()
        .find(|line| !line.starts_with('#'))
        .or_else(|| lines.first())
    else {
        return String::new();
    };
    if lines.len() == 1 {
        return (*shown).to_owned();
    }
    let shown = shown.strip_suffix('\\').map_or(*shown, str::trim_end);
    format!("{shown} \u{2026}")
}

#[cfg(test)]
mod tests {
    use super::one_line;

    #[test]
    fn a_script_of_several_lines_shows_its_first_line_that_does_something() {
        assert_eq!(one_line("bun install\n"), "bun install");
        assert_eq!(one_line("# only a note"), "# only a note");
        assert_eq!(
            one_line("#!/bin/sh\n\n# install\nif [ -e /etc/NIXOS ]; then\n  true\nfi\n"),
            "if [ -e /etc/NIXOS ]; then \u{2026}"
        );
        assert_eq!(one_line("cargo test \\\n  -p ui"), "cargo test \u{2026}");
        assert_eq!(one_line("\n  \n"), "");
    }
}
