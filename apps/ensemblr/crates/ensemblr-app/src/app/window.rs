//! The Main window's options and its opening (phase 7, Builder A):
//! 1280×800 by default, centred, at least 960×600 (the design language,
//! §3.3), the saved size and maximized state, and the saved place where
//! the platform reports one (never on Wayland). Linux draws its own frame
//! and controls; macOS gets a transparent title bar with the traffic
//! lights at `ensemblr_ui::title_bar::TRAFFIC_LIGHTS` (Concierge ADR
//! 0063).

use gpui::base::Root;
use gpui::{App, Entity, WindowHandle, WindowOptions};

use crate::state::app::AppState;
use crate::state::layout::{Layout, SavedWindow};

/// The Wayland app id and the macOS bundle id's stand-in until cutover
/// (phase 7 Q15).
pub(crate) const APP_ID: &str = "dev.soldunov.ensemblr-next";

/// The window's options, at `saved`'s size and place when there is one.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder A implements")]
pub(crate) fn options(saved: Option<&SavedWindow>, cx: &App) -> WindowOptions {
    let _ = (saved, cx);
    unimplemented!("phase 7, Builder A")
}

/// Opens the Main window on `app`, laid out as `layout` says, and focuses
/// it. `None`, logged, when the platform refused the window.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder A implements")]
pub(crate) fn open_main(
    app: Entity<AppState>,
    layout: Entity<Layout>,
    cx: &mut App,
) -> Option<WindowHandle<Root>> {
    let _ = (app, layout, cx);
    unimplemented!("phase 7, Builder A")
}
