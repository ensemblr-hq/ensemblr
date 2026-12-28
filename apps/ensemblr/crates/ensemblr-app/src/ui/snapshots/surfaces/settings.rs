//! Settings' surfaces: the nav's Repository picker and two panes'
//! pickers, the Models pane's default model and General's send shortcut,
//! each opened from its button; the confirmations the two Remove buttons
//! ask; Scripts' Writes to picker and a run script's icon menu;
//! Integrations' Add Machine Identity dialog, and its refusal.

use super::super::surface::Surface;
use super::{dialog, on, surface};

/// Every Settings surface.
pub(super) fn scenes() -> Vec<Surface> {
    vec![
        // The Environment picker beside General's title, opened.
        surface(
            "environment-switcher-open",
            on("environment-settings-header"),
            |d| {
                d.click("settings-environment-switcher");
            },
        ),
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
                // The button sits below the fold at the smaller sizes.
                d.scroll_into_view("infisical-add-from-settings", "settings-pane");
                dialog(d, |d| d.click("infisical-add-from-settings"));
            },
        ),
        surface(
            "surface-settings-add-identity-refused",
            on("integrations-secrets"),
            |d| {
                // The button sits below the fold at the smaller sizes.
                d.scroll_into_view("infisical-add-from-settings", "settings-pane");
                dialog(d, |d| d.click("infisical-add-from-settings"));
                // Add with no client id: the dialog says why and stays.
                d.click("dialog-ok");
            },
        ),
        surface(
            "surface-settings-env-remove-confirm",
            on("settings-environment"),
            |d| dialog(d, |d| d.click("env-remove-0")),
        ),
        surface(
            "surface-settings-script-remove-confirm",
            on("repo-scripts"),
            |d| {
                // The run scripts sit below the fold at the smaller sizes.
                d.scroll_down("scripts-writes-to", 600.);
                dialog(d, |d| d.click("scripts-remove-0"));
            },
        ),
        // Setup and Archive with a script each, under the fold at the smaller
        // sizes.
        surface("surface-settings-lifecycle", on("repo-scripts"), |d| {
            d.scroll_down("scripts-writes-to", 500.);
        }),
        surface("surface-settings-script-icon", on("repo-scripts"), |d| {
            d.scroll_down("scripts-writes-to", 600.);
            d.click("scripts-icon-0");
        }),
        surface("surface-settings-writes-to", on("repo-scripts"), |d| {
            d.click("scripts-writes-to");
        }),
    ]
}
