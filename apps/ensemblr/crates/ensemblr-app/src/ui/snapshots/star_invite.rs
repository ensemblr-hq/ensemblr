//! The invite to star the repository, over a busy Main window.

use ensemblr_ui::star_invite;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window, px};

use super::{Scene, fixtures::crowded, scene};
use crate::state::layout::Layout;
use crate::strings::tray::APP_NAME;
use crate::ui::lockup::app_icon;
use crate::ui::main_window::MainWindow;

/// The invite as it opens.
pub(super) fn scenes() -> Vec<Scene> {
    vec![scene("star-invite", invite)]
}

/// Draws the Main window with `chrome` in `window` and opens the invite over
/// it through `cx`.
fn invite(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    window.defer(cx, |window, cx| {
        let logo = || app_icon(px(star_invite::LOGO));
        star_invite::open(APP_NAME, logo, |_| {}, window, cx);
    });
    main.into()
}
