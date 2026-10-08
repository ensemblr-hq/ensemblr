//! Small pieces the views share: the brand mark, headings, muted text, the
//! icon for each tool and a path's file name.

use std::path::Path;

use gpui::{
    App, FontWeight, Hsla, IntoElement, ParentElement as _, Pixels, SharedString, Styled as _, div,
    hsla,
};
use gpui_component::{ActiveTheme as _, IconName, h_flex};

/// Concierge's accent: the warm orange of the tray icon.
pub(crate) fn brand() -> Hsla {
    hsla(28. / 360., 0.79, 0.57, 1.)
}

/// The tray icon's ring and dot, drawn at `size`.
pub(crate) fn brand_mark(size: Pixels) -> impl IntoElement {
    let ring = size * 0.11;
    h_flex()
        .size(size)
        .flex_none()
        .justify_center()
        .items_center()
        .rounded_full()
        .border(ring)
        .border_color(brand())
        .child(div().size(size * 0.42).rounded_full().bg(brand()))
}

/// A small upper-case label over a group of rows.
pub(crate) fn heading(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let text: SharedString = text.into();
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().muted_foreground)
        .child(text.to_uppercase())
}

/// Secondary text.
pub(crate) fn muted(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// The icon a tool call shows.
pub(crate) fn tool_icon(tool: &str) -> IconName {
    match tool {
        "Bash" | "BashOutput" | "KillShell" => IconName::SquareTerminal,
        "Read" | "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => IconName::FileText,
        "Glob" | "Grep" => IconName::Search,
        "WebFetch" | "WebSearch" => IconName::Globe,
        "Task" | "Agent" => IconName::Bot,
        "TodoWrite" => IconName::CircleCheck,
        tool if tool.starts_with("mcp__") => IconName::Cpu,
        _ => IconName::Asterisk,
    }
}

/// The last part of `path`, or all of it when it has none, as `/` has.
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
