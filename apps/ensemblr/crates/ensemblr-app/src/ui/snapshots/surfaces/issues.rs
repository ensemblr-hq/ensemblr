//! The Issues view's menus, opened from their buttons.

use super::super::surface::Surface;
use super::{on, surface};

/// Returns the surfaces of the Issues view; takes no inputs.
pub(super) fn scenes() -> Vec<Surface> {
    vec![
        surface(
            "surface-issues-source-filter",
            on("issues-view-forges"),
            |driver| driver.click("issues-account-filter"),
        ),
        surface(
            "surface-issues-repository-filter",
            on("issues-view-forges"),
            |driver| driver.click("issues-container-filter"),
        ),
        surface(
            "surface-issues-repository-filter-long",
            on("issues-view-forges-long-list"),
            |driver| driver.click("issues-container-filter"),
        ),
        surface(
            "surface-issues-conflict",
            on("issues-view-forges-conflict"),
            |driver| driver.scroll_down("issues-edit-assignee", 600.),
        ),
        surface(
            "surface-issues-assignees",
            on("issues-view-github-editor"),
            |driver| driver.click("issues-edit-assignee"),
        ),
    ]
}
