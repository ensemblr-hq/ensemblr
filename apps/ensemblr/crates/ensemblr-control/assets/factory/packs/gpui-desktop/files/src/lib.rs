//! The application library: the views, and the function that runs them.

mod home;

pub use home::HomeView;

use gpui_kit::*;

/// Names the window (title and app id), so window rules and `scripts/capture.sh` can find it.
const APP_ID: &str = env!("CARGO_PKG_NAME");

/// The smallest window the layouts are designed for.
const MIN_SIZE: Size<Pixels> = Size {
    width: px(800.),
    height: px(600.),
};

/// Starts the application and opens its main window. The app quits when the last window closes.
pub fn run() {
    application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
            let options = WindowOptions {
                app_id: Some(APP_ID.into()),
                titlebar: Some(TitlebarOptions {
                    title: Some(APP_ID.into()),
                    ..Default::default()
                }),
                window_min_size: Some(MIN_SIZE),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, |_, cx| cx.new(|_| HomeView)).detach_and_log_err(cx);
        });
}
