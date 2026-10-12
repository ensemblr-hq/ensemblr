//! Whether macOS asks for reduced motion: Accessibility's Reduce motion,
//! which `NSWorkspace` reports. It is read again every [`CHECK_EVERY`] and
//! reported when it changes: one property read, where watching for the
//! system's notification would take an observer block and unsafe code for
//! the same answer a moment sooner.

use std::time::Duration;

use objc2_app_kit::NSWorkspace;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::runtime::Io;

/// How often the setting is read again.
const CHECK_EVERY: Duration = Duration::from_secs(3);

/// The setting now and after each change, for as long as anyone listens.
pub(super) fn answers(io: &Io) -> UnboundedReceiver<bool> {
    io.forward(follow)
}

/// Reports the setting now, then whenever it changes. Call it on the tokio
/// runtime.
async fn follow(answers: UnboundedSender<bool>) {
    let mut last = None;
    let mut checks = tokio::time::interval(CHECK_EVERY);
    checks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            () = answers.closed() => return,
            _tick = checks.tick() => {
                let reduced = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
                if last != Some(reduced) {
                    last = Some(reduced);
                    if answers.send(reduced).is_err() {
                        return;
                    }
                }
            }
        }
    }
}
