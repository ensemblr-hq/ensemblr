//! The invite to star the repository, over the Main window.

use std::path::Path;

use ensemblr_ui::star_invite;
use gpui::{IntoElement as _, px};
use gpui_component::ThemeMode;

use super::{render_scenes, surfaces::open_main_size};
use crate::ui::parts::brand_mark;

/// Renders the invite in the least and an ordinary window, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_star_invite() {
    render_scenes(
        &[
            (crate::app::MIN_SIZE, "star-invite-min"),
            ((1440., 900.), "star-invite-large"),
        ],
        render,
    );
}

/// Opens the invite over a Main window of `size` in `mode` and saves it at
/// `path`.
fn render(size: (f32, f32), mode: ThemeMode, path: &Path) {
    let mut opened = open_main_size(mode, size, |_, _| {});
    opened
        .cx
        .update_window(opened.window, |_, window, cx| {
            let logo = || brand_mark(px(star_invite::LOGO)).into_any_element();
            star_invite::open("Concierge", logo, |_| {}, window, cx);
        })
        .unwrap();
    opened.redraw();
    opened.shoot(path);
}
