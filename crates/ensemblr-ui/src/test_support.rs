//! What both apps' view tests do with a test window.

use gpui::VisualTestContext;

/// Lets `cx`'s app settle, then draws its window, so what a test reads next
/// is what a person would see.
pub fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}
