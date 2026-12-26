//! The sidebar in a window too short for its Tasks: at rest, with no
//! scrollbar, and just scrolled, with one (`ensemblr_ui::scrollbars`).

use super::open_main_window;
use std::path::Path;

use gpui::{Modifiers, PlatformInput, ScrollDelta, ScrollEvent, TouchPhase, point, px, size};
use gpui_component::ThemeMode;

use super::{headless_app, projects, settle};

/// Writes the sidebar, `scrolled` or at rest, in `mode`'s theme to `path`. A
/// scrolled one is captured within the second the scrollbar stays.
fn render(scrolled: bool, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| app.update(cx, |app, cx| app.projects_loaded(projects(), cx)));
    let (main, window) = open_main_window(&mut cx, &app, size(px(1280.), px(420.)), mode);
    settle(&main, &mut cx);
    if scrolled {
        cx.update_window(window, |_, window, cx| {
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
        settle(&main, &mut cx);
    }
    let image = cx.capture_screenshot(window).unwrap();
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
