//! What an opened tool call shows, on the sunken step under its line: why
//! it failed, its input (the command, a compact −/+ diff, the URL or query,
//! or pretty JSON) and the start of its output. Concierge's preset puts the
//! raw input under a Details label; Ensemblr's shows input and output at
//! once, and an edit's diff or a test run's failures where it has them.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StyleRefinement, Styled as _, div, transparent_black,
};
use gpui_component::clipboard::Clipboard;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::{Column, frame};
use crate::markdown;
use crate::status_mark::{self as marks, Tone};
use crate::timeline::model::{
    CallInput, CallState, DiffLine, DiffSide, Id, RichResult, TestRun, ToolCall,
};
use crate::timeline::preset::{InputShown, RichResults};
use crate::timeline::words;
use crate::type_ramp::TypeRamp as _;

/// The most lines of an input or of a diff an opened call shows.
const SHOWN_LINES: usize = 40;

/// What `call`, on the line `id` of `column`, opens to. Returns the sunken
/// step; output past [`SHOWN_LINES`] lines, or cut before it got here, is
/// named hidden under it. An image read's Details are its own disclosure, so
/// its input isn't labelled Details again under it; a block's Copy takes the
/// input as written or the output's start, a diff or a test run having none;
/// and an edit whose result is its diff shows the diff once. `cx` supplies
/// the theme and the state of its controls.
pub(super) fn detail(column: &Column, id: &Id, call: &ToolCall, cx: &App) -> AnyElement {
    let rich = call
        .rich
        .as_ref()
        .filter(|_| column.preset.rich_results == RichResults::DiffsAndTests);
    let input_label = match column.preset.input_shown {
        InputShown::BehindDetails if call.image.is_none() => words::DETAILS,
        InputShown::BehindDetails | InputShown::UpFront => words::INPUT,
    };
    let reason = match &call.state {
        CallState::Failed {
            reason: Some(reason),
        } => Some(reason.clone()),
        _ => None,
    };
    let input_text = match &call.input {
        CallInput::Command(text) | CallInput::Url(text) | CallInput::Json(text) => {
            Some(text.clone())
        }
        CallInput::Diff(_) | CallInput::None => None,
    };
    let output_text = call.output_head.clone().filter(|_| rich.is_none());
    let output_hidden = rich.is_none()
        && (call.output_cut
            || output_text
                .as_ref()
                .is_some_and(|head| head.lines().nth(SHOWN_LINES).is_some()));
    let output = match rich {
        Some(RichResult::Diff(lines)) => Some(diff(lines, cx).into_any_element()),
        Some(RichResult::Tests(run)) => Some(tests(run, cx).into_any_element()),
        None => call
            .output_head
            .as_ref()
            .map(|head| text_block(id, "output-text", (head, ""), cx).into_any_element()),
    };
    frame::sunken(cx)
        .children(reason.map(|reason| {
            div()
                .text_color(marks::tone_color(Tone::Failed, cx))
                .child(reason)
        }))
        .children(
            input(id, &call.input, cx)
                .filter(|_| !matches!(rich, Some(RichResult::Diff(_))))
                .map(|input| {
                    v_flex()
                        .gap_1()
                        .child(heading(
                            input_label,
                            copy(id, "copy-input", input_text.clone()),
                            cx,
                        ))
                        .child(input)
                }),
        )
        .children(output.map(|output| {
            v_flex()
                .gap_1()
                .child(heading(
                    words::OUTPUT,
                    copy(id, "copy-output", output_text.clone()),
                    cx,
                ))
                .child(output)
                .when(output_hidden, |part| {
                    part.child(
                        div()
                            .debug_selector(|| "output-cut".into())
                            .text_color(cx.theme().muted_foreground)
                            .child(words::SHOWN_FIRST),
                    )
                })
        }))
        .into_any_element()
}

/// A block's label, with its Copy at the end when it has text to copy.
pub(super) fn heading(label: impl IntoElement, copy: Option<Clipboard>, cx: &App) -> Div {
    h_flex()
        .justify_between()
        .child(frame::label(label, cx))
        .children(copy)
}

/// Copy for `text` on the line `id`, as `name`.
pub(super) fn copy(id: &Id, name: &'static str, text: Option<SharedString>) -> Option<Clipboard> {
    text.map(|text| Clipboard::new(frame::element_id(name, id)).value(text))
}

/// A call's input as it opens, or `None` when it has none.
pub(super) fn input(id: &Id, input: &CallInput, cx: &App) -> Option<AnyElement> {
    match input {
        CallInput::Command(text) => Some(input_block(id, text, language("bash", cx), cx)),
        CallInput::Json(text) => Some(input_block(id, text, language("json", cx), cx)),
        CallInput::Url(text) => Some(input_block(id, text, "", cx)),
        CallInput::Diff(lines) => Some(diff(lines, cx).into_any_element()),
        CallInput::None => None,
    }
}

/// `lang` where Ensemblr applied a code theme, `""` elsewhere: Concierge's
/// tool details stay plain.
fn language(lang: &'static str, cx: &App) -> &'static str {
    if crate::theme::code_surface(cx).is_some() {
        lang
    } else {
        ""
    }
}

/// A call's input `text` in `lang` (`""` for none): the code theme colours
/// a command and JSON, a URL is plain.
fn input_block(id: &Id, text: &SharedString, lang: &str, cx: &App) -> AnyElement {
    text_block(id, "input-text", (text, lang), cx).into_any_element()
}

/// `text` in `lang` (`""` plain) in mono, at most [`SHOWN_LINES`] lines of
/// it, selectable as the history's text is (ledger R.3), keyed by `name` on
/// the line `id`.
fn text_block(id: &Id, name: &'static str, (text, lang): (&SharedString, &str), cx: &App) -> Div {
    let shown = text
        .lines()
        .take(SHOWN_LINES)
        .collect::<Vec<_>>()
        .join("\n");
    let block = StyleRefinement::default()
        .p_0()
        .bg(transparent_black())
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().foreground);
    div().min_w_0().child(
        TextView::markdown(frame::element_id(name, id), markdown::fenced(&shown, lang))
            .selectable(true)
            .style(
                markdown::text_style(crate::type_ramp::SMALL)
                    .code_block(markdown::code_box_with(crate::type_ramp::SMALL, &block)),
            ),
    )
}

/// A compact −/+ diff: removed lines on a red tint, added on a green one.
pub(super) fn diff(lines: &[DiffLine], cx: &App) -> Div {
    let failed = marks::tone_color(Tone::Failed, cx);
    let finished = marks::tone_color(Tone::Finished, cx);
    v_flex()
        .min_w_0()
        .rounded_md()
        .overflow_hidden()
        .font_family(cx.theme().mono_font_family.clone())
        .children(lines.iter().take(SHOWN_LINES).map(|line| {
            let (sign, tint) = match line.side {
                DiffSide::Removed => ("−", Some(failed)),
                DiffSide::Added => ("+", Some(finished)),
                DiffSide::Context => (" ", None),
            };
            div()
                .px_1()
                .when_some(tint, |row, tint| row.bg(tint.opacity(0.12)))
                .text_color(cx.theme().foreground)
                .child(SharedString::from(format!("{sign} {}", line.text)))
        }))
}

/// A test run: its counts, then the tests that failed.
fn tests(run: &TestRun, cx: &App) -> Div {
    let failed = marks::tone_color(Tone::Failed, cx);
    v_flex()
        .gap_1()
        .child(frame::figure(words::tests(run.passed, run.failed), cx))
        .children(run.failures.iter().map(|name| {
            div()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(failed)
                .child(name.clone())
        }))
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::language;
    use crate::theme::{CodeTheme, Contrast, Look, Palette, apply, init_with};

    #[gpui::test]
    fn a_tool_detail_is_fenced_only_once_a_code_theme_is_applied(cx: &mut TestAppContext) {
        for look in [Look::Concierge, Look::Ensemblr] {
            cx.update(|cx| init_with(look, cx));
            assert_eq!(
                cx.update(|cx| language("bash", cx)),
                "",
                "{look:?} before apply"
            );
        }
        cx.update(|cx| {
            apply(
                Look::Concierge,
                Palette::Default,
                Contrast::Normal,
                CodeTheme::Github,
                cx,
            );
        });
        assert_eq!(
            cx.update(|cx| language("json", cx)),
            "",
            "Concierge after apply"
        );
        cx.update(|cx| init_with(Look::Ensemblr, cx));
        cx.update(|cx| {
            apply(
                Look::Ensemblr,
                Palette::Default,
                Contrast::Normal,
                CodeTheme::Github,
                cx,
            );
        });
        assert_eq!(cx.update(|cx| language("json", cx)), "json");
    }
}
