//! The chat tabs' scenes (phase 8, the plan's §5): each part lists its own
//! in its file here: `timeline` (B: T1–T8, A1–A3), `composer` (C: C1–C8),
//! `tabs` (C: B1–B2), `rich` (an answer's code, chart and pictures), from `fixtures` (B: a Session's rows of every kind,
//! its detail and live tail, as `SessionTimeline::with_rows` takes them).

pub(super) mod activity_rows;
mod activity_strip;
pub(crate) mod chips;
pub(super) mod code;
mod code_themes;
pub(super) mod composer;
pub(crate) mod fixtures;
mod harness_errors;
pub(super) mod move_command;
mod picker;
pub(super) mod rich;
mod tabs;
pub(crate) mod timeline;

use super::Scene;

/// Every chat tab scene.
pub(super) fn scenes() -> Vec<Scene> {
    [
        timeline::scenes(),
        activity_strip::scenes(),
        activity_rows::scenes(),
        rich::scenes(),
        code_themes::scenes(),
        harness_errors::scenes(),
        composer::scenes(),
        picker::scenes(),
        tabs::scenes(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
