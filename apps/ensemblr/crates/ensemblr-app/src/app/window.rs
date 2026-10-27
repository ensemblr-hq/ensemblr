//! The Main window's options and its opening (phase 7, Builder A):
//! 1280×800 by default, centred, at least 960×600 (the design language,
//! §3.3), the saved size and maximized state, and the saved place where
//! the platform reports one (never on Wayland). Linux draws its own frame
//! and controls; macOS gets a transparent title bar with the traffic
//! lights at `ensemblr_ui::title_bar::TRAFFIC_LIGHTS` (Concierge ADR
//! 0063).

use ensemblr_core::product::Product;
use ensemblr_ui::title_bar::Chrome;
use gpui::base::Root;
use gpui::{
    App, AppContext as _, Bounds, Entity, Pixels, Size, WindowBounds, WindowHandle, WindowOptions,
    point, px, size,
};

use crate::state::app::AppState;
use crate::state::layout::{Layout, SavedWindow};
use crate::ui::main_window::MainWindow;

/// The Wayland app id and the macOS bundle id's stand-in (phase 7 Q15),
/// fixed by this build's channel.
pub(crate) const APP_ID: &str = app_id(Product::built());

const fn app_id(product: Product) -> &'static str {
    product.channel.spec().app_id
}

/// The window's title, which the desktop shows in its task switcher.
const TITLE: &str = "Ensemblr";

/// The smallest the window gets: half a 1920 screen, and a 1366×768
/// laptop's usable height (ADR 0119).
pub(crate) const MIN_SIZE: Size<Pixels> = size(px(960.), px(600.));

/// The size a first launch opens at.
const DEFAULT_SIZE: Size<Pixels> = size(px(1280.), px(800.));

/// The window's options, at `saved`'s size and place when there is one.
pub(crate) fn options(saved: Option<&SavedWindow>, cx: &App) -> WindowOptions {
    let opening = saved.map_or(DEFAULT_SIZE, |saved| {
        size(
            px(saved.width.max(MIN_SIZE.width.as_f32())),
            px(saved.height.max(MIN_SIZE.height.as_f32())),
        )
    });
    let place = saved.and_then(|saved| Some(point(px(saved.x?), px(saved.y?))));
    let bounds = place.map_or_else(
        || Bounds::centered(None, opening, cx),
        |origin| Bounds {
            origin,
            size: opening,
        },
    );
    let window_bounds = if saved.is_some_and(|saved| saved.maximized) {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    };
    WindowOptions {
        window_bounds: Some(window_bounds),
        window_min_size: Some(MIN_SIZE),
        app_id: Some(APP_ID.to_owned()),
        ..platform_options()
    }
}

/// Whether the platform reports where a window is: X11 and macOS do;
/// Wayland never tells a client its place, so none is kept (ADR 0116).
pub(crate) fn place_known(cx: &App) -> bool {
    cfg!(target_os = "macos") || cx.compositor_name() == "X11"
}

/// Opens the Main window on `app`, laid out as `layout` says, and focuses
/// it. `None`, logged, when the platform refused the window.
pub(crate) fn open_main(
    app: Entity<AppState>,
    layout: Entity<Layout>,
    cx: &mut App,
) -> Option<WindowHandle<Root>> {
    let saved = layout.read(cx).saved().window;
    let opened = cx.open_window(options(saved.as_ref(), cx), |window, cx| {
        let chrome = Chrome::of(window);
        let view = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
        // Light or dark follows the window, and the desktop's accessibility
        // settings are read again on activation (phase 15).
        crate::state::appearance::follow_window(window, cx);
        cx.new(|cx| Root::new(view, window, cx))
    });
    match opened {
        Ok(window) => {
            cx.activate(true);
            let _ = window.update(cx, |_, window, _| window.activate_window());
            Some(window)
        }
        Err(error) => {
            tracing::error!(%error, "couldn't open the Main window");
            None
        }
    }
}

/// The window draws its own title bar and rounded frame, so it looks the
/// same on every desktop, GNOME included, which draws none for us. The
/// frame asks for blur behind its rounded shape itself (Concierge's).
#[cfg(not(target_os = "macos"))]
fn platform_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(gpui::TitlebarOptions {
            title: Some(TITLE.into()),
            ..gpui_component::TitleBar::title_bar_options()
        }),
        window_decorations: Some(gpui::WindowDecorations::Client),
        window_background: gpui::WindowBackgroundAppearance::Transparent,
        ..gpui_component::TitleBar::window_options()
    }
}

/// AppKit draws the frame, its shadow and the traffic lights, which sit in
/// the app's own title band; the band moves the window and answers a
/// double click itself (ADR 0063).
#[cfg(target_os = "macos")]
fn platform_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(gpui::TitlebarOptions {
            title: Some(TITLE.into()),
            appears_transparent: true,
            traffic_light_position: Some(ensemblr_ui::title_bar::TRAFFIC_LIGHTS),
        }),
        window_background: gpui::WindowBackgroundAppearance::Transparent,
        ..gpui_component::TitleBar::window_options()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, WindowBounds, px};

    use super::{MIN_SIZE, app_id, options};
    use crate::state::layout::SavedWindow;
    use ensemblr_core::product::{Channel, Product, UpdatePolicy};

    fn bounds(saved: Option<&SavedWindow>, cx: &mut TestAppContext) -> WindowBounds {
        cx.update(|cx| options(saved, cx)).window_bounds.unwrap()
    }

    #[test]
    fn each_channel_has_its_own_desktop_identity() {
        let release = Product {
            channel: Channel::Release,
            update_policy: UpdatePolicy::Developer,
        };
        assert_eq!(app_id(release), "dev.soldunov.ensemblr");
        assert_eq!(
            app_id(Product {
                channel: Channel::Canary,
                ..release
            }),
            "dev.soldunov.ensemblr-canary"
        );
        assert_eq!(
            app_id(Product {
                channel: Channel::Dev,
                ..release
            }),
            "dev.soldunov.ensemblr-next"
        );
    }

    #[gpui::test]
    fn a_first_launch_opens_1280_by_800_and_never_smaller_than_960_by_600(cx: &mut TestAppContext) {
        let WindowBounds::Windowed(first) = bounds(None, cx) else {
            panic!("a first launch opens windowed");
        };
        assert_eq!((first.size.width, first.size.height), (px(1280.), px(800.)));
        let shrunk = SavedWindow {
            width: 400.,
            height: 300.,
            x: None,
            y: None,
            maximized: false,
        };
        let WindowBounds::Windowed(shrunk) = bounds(Some(&shrunk), cx) else {
            panic!("windowed");
        };
        assert_eq!(shrunk.size, MIN_SIZE);
        assert_eq!(
            cx.update(|cx| options(None, cx)).window_min_size,
            Some(MIN_SIZE)
        );
    }

    #[gpui::test]
    fn the_saved_size_place_and_maximized_state_come_back(cx: &mut TestAppContext) {
        let saved = SavedWindow {
            width: 1500.,
            height: 950.,
            x: Some(80.),
            y: Some(60.),
            maximized: true,
        };
        let WindowBounds::Maximized(restore) = bounds(Some(&saved), cx) else {
            panic!("it was maximized");
        };
        assert_eq!((restore.origin.x, restore.origin.y), (px(80.), px(60.)));
        assert_eq!(
            (restore.size.width, restore.size.height),
            (px(1500.), px(950.))
        );
    }
}
