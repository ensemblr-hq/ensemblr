//! Settings' surfaces: the nav's Repository picker and two panes'
//! pickers, the Models pane's default model and General's send shortcut,
//! each opened from its button; and the Sync status popover from the
//! sidebar's footer; Integrations' Add Machine Identity dialog, and its
//! refusal.

use super::super::surface::Surface;
use super::{on, surface};

/// Every Settings and Sync surface.
pub(super) fn scenes() -> Vec<Surface> {
    vec![
        surface(
            "surface-settings-project",
            on("settings-environment"),
            |d| {
                d.click("settings-project");
            },
        ),
        surface(
            "surface-settings-default-model",
            on("settings-models"),
            |d| {
                d.click("app.models.defaultModel");
            },
        ),
        surface(
            "surface-settings-send-shortcut",
            on("settings-general"),
            |d| {
                d.click("app.general.sendShortcut");
            },
        ),
        surface(
            "surface-settings-add-identity",
            on("integrations-secrets"),
            |d| {
                super::dialog(d, |d| d.click("infisical-add-from-settings"));
            },
        ),
        surface(
            "surface-settings-add-identity-refused",
            on("integrations-secrets"),
            |d| {
                super::dialog(d, |d| d.click("infisical-add-from-settings"));
                // Add with no client id: the dialog says why and stays.
                d.click("infisical-add-confirm");
            },
        ),
        surface("surface-sync-status", on("sync-board"), |d| {
            d.click("sync-status");
        }),
    ]
}
