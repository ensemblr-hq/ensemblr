//! Whether the system asks for reduced motion, kept current while the app
//! runs: from the settings portal on Linux, from the Accessibility setting
//! on macOS, and handed to GPUI, which holds every animation still while
//! the system asks. Where nothing started the watcher, or the system says
//! nothing, motion stays on.

#[cfg(target_os = "linux")]
use ensemblr_desktop::a11y;
use gpui::App;
#[cfg(target_os = "linux")]
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::runtime::Io;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
use macos::answers;

/// Whether the desktop asks for reduced motion now and after each change, as
/// `ensemblr-desktop` reads it from the settings portal on `io`'s runtime. A
/// desktop that says nothing asks for none.
#[cfg(target_os = "linux")]
fn answers(io: &Io) -> UnboundedReceiver<bool> {
    io.forward(|answers| async move {
        let (changes, mut desktop) = unbounded_channel();
        tokio::join!(follow(changes), async move {
            while let Some(said) = desktop.recv().await {
                if answers.send(said.reduce_motion.unwrap_or(false)).is_err() {
                    break;
                }
            }
        });
    })
}

/// Sends what the desktop says into `changes`, now and after each change,
/// while the portal answers. Returns nothing.
///
/// A failure is logged under the target and words Concierge has always used,
/// so `CONCIERGE_LOG=concierge_app::state::motion=debug` says why motion is
/// no longer reduced.
#[cfg(target_os = "linux")]
async fn follow(changes: UnboundedSender<a11y::Desktop>) {
    if let Err(error) = a11y::watch(&changes).await {
        tracing::debug!(
            target: "concierge_app::state::motion::linux",
            %error,
            "can't follow the desktop's reduced-motion setting"
        );
    }
}

/// Starts following the system's setting on `io`, and hands each answer to
/// the app `cx`.
pub(crate) fn start(io: &Io, cx: &mut App) {
    let mut changes = answers(io);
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
