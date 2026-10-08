//! Small pieces the views share: the brand mark, headings, muted text, the
//! icon for each tool and Trigger, a path's file name and the time now.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    App, FontWeight, Hsla, IntoElement, ParentElement as _, Pixels, SharedString, Styled as _, div,
    hsla,
};
use gpui_component::{ActiveTheme as _, IconName, h_flex};

use crate::model::automations::TriggerKind;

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

/// The icon an Automation shows for what starts its Runs.
pub(crate) const fn trigger_icon(kind: TriggerKind) -> IconName {
    match kind {
        TriggerKind::Schedule => IconName::Calendar,
        TriggerKind::WatchedFolder => IconName::FolderOpen,
        TriggerKind::LocalWebhook => IconName::Globe,
        TriggerKind::LoginOrWake => IconName::Sun,
        TriggerKind::TerminalCommand => IconName::SquareTerminal,
    }
}

/// The time now, in milliseconds since the Unix epoch, as the daemon counts
/// it.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}
