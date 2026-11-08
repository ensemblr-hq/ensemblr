//! The menus THE-277 adds, for a person to look at beside the app's other
//! menus: a picture's right-click menu, the same menu for a file that is
//! gone, and the Task header's menu of the places it opens in the file
//! manager. The header's button itself shows in `main-task-*.png`.

use std::path::Path;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window,
    div, px, size,
};
use gpui_component::menu::PopupMenu;
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

use super::{headless_app, task_id};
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

/// A menu on the window's background.
struct Menu {
    menu: Entity<PopupMenu>,
}

impl Render for Menu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_6()
            .bg(cx.theme().background)
            .child(self.menu.clone())
    }
}

fn render(scene: Scene, picture: &Path, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let picture = picture.to_path_buf();
    let window = cx
        .open_window(size(px(300.), px(260.)), |window, cx| {
            let menu = PopupMenu::build(window, cx, |menu, window, cx| match scene {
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
            });
            let view = cx.new(|_| Menu { menu });
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_file_menus() {
    let directory = super::directory();
    std::fs::create_dir_all(&directory).unwrap();
    let files = tempfile::tempdir().unwrap();
    let picture = files.path().join("chart.png");
    std::fs::write(&picture, b"a picture").unwrap();
    for (scene, name) in [
        (Scene::Picture, "file-menu"),
        (Scene::Missing, "file-menu-missing"),
        (Scene::Places, "task-places-menu"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(
                scene,
                &picture,
                mode,
                &directory.join(format!("{name}-{suffix}.png")),
            );
        }
    }
}
