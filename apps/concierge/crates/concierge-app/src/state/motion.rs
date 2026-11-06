//! Whether the system asks for reduced motion, kept current while the app
//! runs: from the settings portal on Linux, from the Accessibility setting
//! on macOS, and handed to GPUI, which holds every animation still while
//! the system asks. Where nothing started the watcher, or the system says
//! nothing, motion stays on.

use gpui::App;

use crate::runtime::Io;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

/// Starts following the system's setting.
pub(crate) fn start(io: &Io, cx: &mut App) {
    let mut changes = platform::answers(io);
    cx.spawn(async move |cx| {
        while let Some(reduced) = changes.recv().await {
            cx.update(|cx| {
                apply(reduced, cx);
                cx.refresh_windows();
            });
        }
    })
    .detach();
}

/// Tests set the answer directly.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn set_for_test(reduced: bool, cx: &mut App) {
    apply(reduced, cx);
}

/// Takes the system's answer: GPUI holds every animation still while it
/// asks for reduced motion, the shared marks' arcs and spinners among them.
fn apply(reduced: bool, cx: &mut App) {
    cx.set_reduce_motion(reduced);
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::apply;

    #[gpui::test]
    fn the_systems_answer_reaches_gpuis_animations_too(cx: &mut TestAppContext) {
        cx.update(|cx| {
            apply(true, cx);
            assert!(cx.reduce_motion());
            apply(false, cx);
            assert!(!cx.reduce_motion());
        });
    }
}
