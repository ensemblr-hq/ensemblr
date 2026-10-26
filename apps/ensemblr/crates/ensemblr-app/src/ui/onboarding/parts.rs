//! What the wizard's steps share: a card on the surface, a status pill,
//! a line of code, and a Harness's mark.

use ensemblr_core::HarnessId;
use gpui::{
    AnyElement, App, ElementId, Hsla, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, div, px, svg,
};
use gpui_component::{ActiveTheme as _, h_flex};

/// A pill's height (the design language, §2.3).
const PILL: f32 = 20.;

/// A Harness mark's side.
pub(super) const MARK: f32 = 20.;

/// A card: the surface, a hairline edge, `rounded_lg`; picked, it takes
/// the 7% ink and an ink edge.
pub(super) fn card(id: impl Into<ElementId>, picked: bool, cx: &App) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .w_full()
        .px_4()
        .py_3()
        .rounded_lg()
        .border_1()
        .border_color(if picked {
            cx.theme().foreground
        } else {
            cx.theme().border
        })
        .bg(if picked {
            cx.theme().background.blend(cx.theme().sidebar_accent)
        } else {
            cx.theme().background
        })
}

/// How a pill is tinted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    /// Finished's hue: ready, connected.
    Good,
    /// Failed's hue: something to fix.
    Bad,
    /// No hue: optional, not checked yet.
    Neutral,
}

/// A 20 px pill, its text the tone's and its fill the tone at 10% (16% in
/// dark mode) on the surface.
pub(super) fn pill(text: &'static str, tone: Tone, cx: &App) -> AnyElement {
    let hues = ensemblr_ui::theme::hues(cx);
    let tint = if cx.theme().is_dark() { 0.16 } else { 0.10 };
    let (fill, ink): (Hsla, Hsla) = match tone {
        Tone::Good => (hues.finished.opacity(tint), hues.finished_text),
        Tone::Bad => (hues.failed.opacity(tint), hues.failed_text),
        Tone::Neutral => (
            cx.theme().foreground.opacity(0.06),
            cx.theme().muted_foreground,
        ),
    };
    h_flex()
        .flex_none()
        .h(px(PILL))
        .px_2()
        .rounded_full()
        .bg(fill)
        .text_xs()
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(ink)
        .child(text)
        .into_any_element()
}

/// `text` in the mono face at 12 px: a version, a path, a command.
pub(super) fn mono(text: impl Into<SharedString>, cx: &App) -> gpui::Div {
    div()
        .min_w_0()
        .truncate()
        .font_family(cx.theme().mono_font_family.clone())
        .text_xs()
        .child(text.into())
}

/// `harness`'s mark, in `color`.
pub(super) fn mark(harness: HarnessId, color: Hsla) -> AnyElement {
    let path = match harness {
        HarnessId::ClaudeCode => "icons/claude.svg",
        HarnessId::Codex => "icons/codex.svg",
        HarnessId::Pi => "icons/pi.svg",
        HarnessId::Fake => "icons/ensemblr.svg",
    };
    svg()
        .path(path)
        .flex_none()
        .size(px(MARK))
        .text_color(color)
        .into_any_element()
}
