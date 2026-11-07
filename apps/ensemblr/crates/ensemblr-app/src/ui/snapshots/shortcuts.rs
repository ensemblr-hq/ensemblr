//! Builder B's scenes: the shortcut reference (plan §3.6 #38–39), with
//! Linux's keycaps on the Linux chrome and the Mac's on the Mac chrome.

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::shortcuts;
use ensemblr_ui::keys::KeyStyle;

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("shortcuts-dialog", shortcuts_dialog),
        scene("shortcuts-filtered", shortcuts_filtered),
    ]
}

/// The crowded window with the reference open, filtered by `filter`.
fn with_reference(
    chrome: Chrome,
    filter: Option<&'static str>,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    cx.set_global(KeyStyle {
        mac: matches!(chrome, Chrome::Mac { .. }),
    });
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        shortcuts::show(filter, window, cx);
    });
    main.into()
}

/// The whole reference.
fn shortcuts_dialog(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with_reference(chrome, None, window, cx)
}

/// Filtered by "tab".
fn shortcuts_filtered(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with_reference(chrome, Some("tab"), window, cx)
}
