//! What view tests share: a Main window over an app, its Chrome, and a wait
//! that draws frames.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AppContext as _, TestAppContext, WindowControls};

use crate::state::app::AppState;
use crate::state::fake_daemon::wait_until_window;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Opens a test Main window over `app` in `cx`. Returns the window's context.
pub(crate) fn open_window(
    app: gpui::Entity<AppState>,
    cx: &mut TestAppContext,
) -> &mut gpui::VisualTestContext {
    let chrome = linux();
    let layout = cx.new(|_| Layout::in_memory());
    cx.add_window_view(|window, cx| MainWindow::new(app, layout, chrome, window, cx))
        .1
}

/// Returns the Chrome of a decorated Linux window with every window control,
/// for tests.
pub(crate) fn linux() -> Chrome {
    Chrome::Linux {
        controls: WindowControls::default(),
        decorated: true,
    }
}

/// Runs the window of `cx`, drawing a frame after each look, until the daemon
/// or the view reaches the condition `done` tests.
#[track_caller]
pub(crate) fn settle(
    cx: &mut gpui::VisualTestContext,
    mut done: impl FnMut(&mut gpui::VisualTestContext) -> bool,
) {
    wait_until_window(cx, |cx| {
        let there = done(cx);
        if !there {
            cx.update(gpui::Window::simulate_next_frame);
        }
        there
    });
}
