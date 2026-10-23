//! Offscreen rendering for snapshot tests, so every app renders its
//! snapshots the same way. Behind the `test-support` feature: GPUI's
//! headless app is test-support only.

use std::sync::Arc;

use gpui::HeadlessAppContext;

use crate::assets::Assets;
use crate::theme;

/// A headless app that draws as the app does: with the platform's text
/// system, the shared icons, and the fonts and themes [`theme::init`] sets
/// up. Its windows render on the GPU, offscreen.
#[must_use]
pub fn headless() -> HeadlessAppContext {
    let text_system = gpui::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(Assets),
        gpui::platform::current_headless_renderer,
    );
    cx.update(theme::init);
    cx
}
