//! The sidebar in a window too short for its Tasks: at rest, with no
//! scrollbar, and just scrolled, with one (`ensemblr_ui::scrollbars`).

use std::path::Path;

use gpui::{
    AppContext as _, Modifiers, PlatformInput, ScrollDelta, ScrollEvent, TouchPhase, point, px,
    size,
};
use gpui_component::{Theme, ThemeMode};

use super::{headless_app, projects, settle};
use crate::ui::main_window::MainWindow;

fn render(scrolled: bool, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| app.update(cx, |app, cx| app.projects_loaded(projects(), cx)));
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(420.)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    settle(&main, &mut cx);
    if scrolled {
        cx.update_window(window.into(), |_, window, cx| {
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(120.), px(240.)),
                    delta: ScrollDelta::Pixels(point(px(0.), px(-120.))),
                    modifiers: Modifiers::default(),
                    touch_phase: TouchPhase::Moved,
                    ..Default::default()
                }),
                cx,
            );
        })
        .unwrap();
        // Captured within the second the bar stays after a scroll.
        settle(&main, &mut cx);
    }
    let image = cx.capture_screenshot(window.into()).unwrap();
    super::save(&image, path);
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_sidebar() {
    super::render_scenes(
        &[(false, "sidebar-at-rest"), (true, "sidebar-scrolling")],
        render,
    );
}
