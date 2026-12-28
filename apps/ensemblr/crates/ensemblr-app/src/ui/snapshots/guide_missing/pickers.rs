//! Each picker whose open menu a guide pictures, over the scene that shows
//! its button.

use super::{existing, guide};
use crate::ui::snapshots::surface::Surface;

/// Returns a scene for each picker, its menu open.
pub(super) fn surfaces() -> Vec<Surface> {
    [settings(), dialogs(), tracker()]
        .into_iter()
        .flatten()
        .collect()
}

/// Returns the scenes of the Settings pickers.
fn settings() -> Vec<Surface> {
    vec![
        guide(
            "guide-pick-code-theme",
            |c, w, cx| existing("settings-appearance", c, w, cx),
            Some(|d| {
                d.scroll_into_view("app.appearance.codeTheme", "settings-pane");
                d.click("app.appearance.codeTheme");
            }),
        ),
        guide(
            "guide-pick-thinking",
            |c, w, cx| existing("settings-models", c, w, cx),
            Some(|d| {
                d.scroll_into_view("app.models.defaultThinkingLevel", "settings-pane");
                d.click("app.models.defaultThinkingLevel");
            }),
        ),
        guide(
            "guide-pick-repo-switch",
            |c, w, cx| existing("repo-git", c, w, cx),
            Some(|d| {
                d.scroll_into_view("git-delete-on-archive", "settings-pane");
                d.scroll_down("settings-pane", 250.);
                d.click("git-delete-on-archive");
            }),
        ),
        guide(
            "guide-pick-secrets-project",
            |c, w, cx| existing("repo-secrets-detected", c, w, cx),
            Some(|d| {
                d.scroll_into_view("secrets-link-project", "settings-pane");
                d.click("secrets-link-project");
            }),
        ),
        guide(
            "guide-pick-secrets-environment",
            |c, w, cx| existing("repo-secrets-detected", c, w, cx),
            Some(|d| {
                d.scroll_into_view("secrets-link-environment", "settings-pane");
                d.click("secrets-link-environment");
            }),
        ),
        guide(
            "guide-pick-secrets-workspace",
            |c, w, cx| existing("repo-secrets-detected", c, w, cx),
            Some(|d| {
                d.scroll_into_view("secrets-link-workspace", "settings-pane");
                d.click("secrets-link-workspace");
            }),
        ),
        guide(
            "guide-pick-secrets-account",
            |c, w, cx| existing("repo-secrets-committed-ambiguous", c, w, cx),
            Some(|d| {
                d.scroll_into_view("secrets-link-account", "settings-pane");
                d.click("secrets-link-account");
            }),
        ),
    ]
}

/// Returns the scenes of the Secrets rows, Scripts and dialog pickers.
fn dialogs() -> Vec<Surface> {
    vec![
        guide(
            "guide-pick-secrets-scope",
            |c, w, cx| existing("repo-secrets-detected", c, w, cx),
            Some(|d| {
                d.scroll_into_view("secrets-row-scope", "settings-pane");
                d.scroll_down("settings-pane", 250.);
                d.click("secrets-row-scope");
            }),
        ),
        guide(
            "guide-pick-run-mode",
            |c, w, cx| existing("repo-scripts", c, w, cx),
            Some(|d| {
                d.scroll_into_view("scripts-run-mode", "settings-pane");
                d.scroll_down("settings-pane", 250.);
                d.click("scripts-run-mode");
            }),
        ),
        guide(
            "guide-pick-default-script",
            |c, w, cx| existing("repo-scripts", c, w, cx),
            Some(|d| {
                d.scroll_into_view("scripts-default", "settings-pane");
                d.click("scripts-default");
            }),
        ),
        guide(
            "guide-pick-create-from-project",
            |c, w, cx| existing("create-from-branches", c, w, cx),
            Some(|d| d.click("create-from-project")),
        ),
        guide(
            "guide-pick-issue-project",
            |c, w, cx| existing("new-workspace-issues", c, w, cx),
            Some(|d| d.click("issue-project")),
        ),
        guide(
            "guide-pick-issue-assignee",
            |c, w, cx| existing("new-workspace-issues", c, w, cx),
            Some(|d| d.click("issue-assignee")),
        ),
    ]
}

/// Returns the scenes of the Connector and issue pickers.
fn tracker() -> Vec<Surface> {
    vec![
        guide(
            "guide-pick-connector-setting",
            |c, w, cx| existing("connectors-open", c, w, cx),
            Some(|d| d.click("composer-connector-docs-setting")),
        ),
        guide(
            "guide-pick-issue-state",
            |c, w, cx| existing("issues-editor", c, w, cx),
            Some(|d| d.click("linear-state")),
        ),
        guide(
            "guide-pick-issue-person",
            |c, w, cx| existing("issues-editor", c, w, cx),
            Some(|d| d.click("linear-assignee-pick")),
        ),
        guide(
            "guide-pick-issue-priority",
            |c, w, cx| existing("issues-editor", c, w, cx),
            Some(|d| d.click("linear-priority")),
        ),
    ]
}
