//! The states sheet (climb 3): every control type in every state, as
//! `ensemblr_ui::snapshots::states_sheet` draws it for both apps, at the
//! minimum window and at 1440×900.

use std::path::Path;

use ensemblr_ui::snapshots::states_sheet::StatesSheet;
use gpui::{AppContext as _, px, size};
use gpui_component::{Theme, ThemeMode};

use super::snapshot_app;

fn render((width, height): (f32, f32), mode: ThemeMode, path: &Path) {
    let mut cx = snapshot_app();
    let mut sheet = None;
    let window = cx
        .open_window(size(px(width), px(height)), |window, cx| {
            let view = cx.new(|_| StatesSheet);
            sheet = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let sheet = sheet.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    super::settle(&sheet, &mut cx);
    let image = cx.capture_screenshot(window.into()).unwrap();
    super::save(&image, path);
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_states_sheet() {
    super::render_scenes(
        &[
            (crate::app::MIN_SIZE, "states-sheet-min"),
            ((1440., 900.), "states-sheet-1440x900"),
        ],
        render,
    );
}
