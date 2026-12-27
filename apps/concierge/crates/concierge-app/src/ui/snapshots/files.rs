//! The menus THE-277 adds, for a person to look at beside the app's other
//! menus: a picture's right-click menu, the same menu for a file that is
//! gone, and the Task header's menu of the places it opens in the file
//! manager. The header's button itself shows in `main-task-*.png`.

use std::path::Path;

use gpui::{px, size};
use gpui_component::ThemeMode;

use super::{headless_app, shoot_menu, task_id};
use crate::model::file_menu::task_places;
use crate::ui::file_menu::{FileTarget, file_items};
use crate::ui::folders::places_menu;

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// A picture's menu.
    Picture,
    /// The menu of a file that is no longer on disk.
    Missing,
    /// The header's menu of a Task in a Project with a Folder of its own.
    Places,
}

/// Writes `scene`'s menu over the file at `picture`, in `mode`'s theme, to
/// `path`.
fn render(scene: Scene, picture: &Path, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let picture = picture.to_path_buf();
    let size = size(px(300.), px(260.));
    shoot_menu(
        &mut cx,
        size,
        mode,
        path,
        move |menu, window, cx| match scene {
            Scene::Picture => file_items(menu, &FileTarget::of(&picture), &app, window, cx),
            Scene::Missing => file_items(
                menu,
                &FileTarget::of(&picture.with_file_name("deleted.png")),
                &app,
                window,
                cx,
            ),
            Scene::Places => places_menu(
                menu,
                task_id(1),
                &task_places(
                    true,
                    &["/home/me/Documents/Invoices".into()],
                    &["/home/me/Downloads/Bank statements".into()],
                ),
                &app,
                window,
                cx,
            ),
        },
    );
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_file_menus() {
    let files = tempfile::tempdir().unwrap();
    let picture = files.path().join("chart.png");
    std::fs::write(&picture, b"a picture").unwrap();
    super::render_scenes(
        &[
            (Scene::Picture, "file-menu"),
            (Scene::Missing, "file-menu-missing"),
            (Scene::Places, "task-places-menu"),
        ],
        |scene, mode, path| render(scene, &picture, mode, path),
    );
}
