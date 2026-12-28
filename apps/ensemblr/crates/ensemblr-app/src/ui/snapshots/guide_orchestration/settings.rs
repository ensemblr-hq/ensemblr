//! Settings scrolled to the compute queue and to Delegation, and a role's
//! Add model picker.

use ensemblr_core::config::spec::SettingId;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use serde_json::json;

use super::super::settings::usual_pane_with;
use super::super::surface::{Driver, Surface};
use super::guide;
use crate::model::settings::Pane;

/// Returns the settings' guide scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide(
            "guide-orch-settings-compute-queue",
            compute_queue,
            Some(|d| d.scroll_down("settings-pane", 1100.)),
        ),
        guide(
            "guide-orch-settings-delegation",
            delegation,
            Some(to_delegation),
        ),
        guide(
            "guide-orch-settings-add-model",
            delegation,
            Some(|d| {
                to_delegation(d);
                d.click("role-add-coder");
            }),
        ),
    ]
}

/// Scrolls Models to its end, where Delegation is.
fn to_delegation(d: &mut Driver<'_>) {
    d.scroll_down("settings-pane", 4000.);
}

/// General with one pattern added to what counts as heavy.
fn compute_queue(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let value = json!(["docker compose build"]);
    usual_pane_with(
        Pane::General,
        SettingId::QueueExtraPatterns,
        value,
        chrome,
        window,
        cx,
    )
}

/// Models with three roles holding models.
fn delegation(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let value = json!([
        { "modelId": "claude-opus-4-1", "roles": ["sage"], "runtime": "claude" },
        { "modelId": "claude-sonnet-4-5", "roles": ["coder", "builder"], "runtime": "claude" },
        { "modelId": "gpt-5-codex", "roles": ["coder"], "runtime": "codex" },
    ]);
    usual_pane_with(
        Pane::Models,
        SettingId::RoleAssignments,
        value,
        chrome,
        window,
        cx,
    )
}
