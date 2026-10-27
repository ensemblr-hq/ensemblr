//! Accessibility's Display settings on macOS, from `NSWorkspace`.

use objc2_app_kit::NSWorkspace;
use tokio::sync::mpsc::UnboundedSender;

use super::Desktop;

/// Reduce motion and Increase contrast, as they are now.
pub(super) fn read() -> Desktop {
    let workspace = NSWorkspace::sharedWorkspace();
    Desktop {
        reduce_motion: Some(workspace.accessibilityDisplayShouldReduceMotion()),
        increase_contrast: Some(workspace.accessibilityDisplayShouldIncreaseContrast()),
    }
}

/// Sends [`read`] once: the app reads again when it comes to the front.
#[expect(
    clippy::needless_pass_by_value,
    reason = "Linux's follow keeps the sender, and both share one signature"
)]
pub(super) fn follow(changes: UnboundedSender<Desktop>) -> std::future::Ready<()> {
    let _gone = changes.send(read());
    std::future::ready(())
}
