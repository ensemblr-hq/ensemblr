//! Small pieces the views share: the brand mark, headings, muted text, the
//! icon for each tool and Trigger, a path's file name and the time now.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    App, Bounds, FontWeight, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels,
    SharedString, Styled as _, canvas, div, hsla, point, px,
};
use gpui_component::{ActiveTheme as _, IconName};

use crate::mark;
use crate::model::automations::TriggerKind;

/// Concierge's accent: the warm orange of the mark's amber disc.
pub(crate) fn brand() -> Hsla {
    hsla(28. / 360., 0.79, 0.57, 1.)
}

/// The light where the mark's discs overlap.
fn brand_glow() -> Hsla {
    hsla(36. / 360., 1., 0.74, 1.)
}

/// The mark, drawn at `size`: a neutral disc and an amber one, lit where
/// they overlap, as in the app icon.
pub(crate) fn brand_mark(size: Pixels) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |bounds, (), window, cx| {
            let neutral = cx.theme().foreground.opacity(0.7);
            for (outline, color) in [
                (mark::FIRST_ALONE, neutral),
                (mark::SECOND_ALONE, brand()),
                (mark::LENS, brand_glow()),
            ] {
                match mark_path(outline, bounds) {
                    Ok(path) => window.paint_path(path, color),
                    Err(error) => tracing::warn!(%error, "couldn't draw the mark"),
                }
            }
        },
    )
    .size(size)
    .flex_none()
}

/// One region of the mark, scaled into `bounds`.
fn mark_path(
    outline: mark::Outline,
    bounds: Bounds<Pixels>,
) -> Result<gpui::Path<Pixels>, impl std::fmt::Display> {
    let side = bounds.size.width.min(bounds.size.height);
    let at = |(x, y): mark::Point| bounds.origin + point(side * x, side * y);
    let radius = side * mark::RADIUS;
    let mut path = PathBuilder::fill();
    path.move_to(at(outline.from));
    for arc in outline.arcs {
        path.arc_to(
            point(radius, radius),
            px(0.),
            arc.large,
            arc.clockwise,
            at(arc.to),
        );
    }
    path.close();
    path.build()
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
