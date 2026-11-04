//! Whether the system asks for reduced motion, kept current while the app
//! runs: from the settings portal on Linux, from the Accessibility setting
//! on macOS. Views ask [`reduced`]; where nothing started the watcher, or
//! the system says nothing, motion stays on.

use gpui::{App, Global};

use crate::runtime::Io;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

/// The system's current answer.
#[derive(Debug, Clone, Copy)]
struct ReducedMotion(bool);

impl Global for ReducedMotion {}

/// Whether the system asks for less motion.
pub(crate) fn reduced(cx: &App) -> bool {
    cx.try_global::<ReducedMotion>()
        .is_some_and(|motion| motion.0)
}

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

/// Takes the system's answer: the views read it through [`reduced`], and
/// GPUI's own animations, gpui-component's spinners among them, stop only
/// when GPUI hears it too.
fn apply(reduced: bool, cx: &mut App) {
    cx.set_global(ReducedMotion(reduced));
    cx.set_reduce_motion(reduced);
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::{apply, reduced};

    #[gpui::test]
    fn the_systems_answer_reaches_gpuis_animations_too(cx: &mut TestAppContext) {
        cx.update(|cx| {
            apply(true, cx);
            assert!(reduced(cx) && cx.reduce_motion());
            apply(false, cx);
            assert!(!reduced(cx) && !cx.reduce_motion());
        });
    }
}
