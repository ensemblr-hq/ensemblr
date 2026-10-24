//! The long transcript's steps (phase 8, Builder A; the plan's §4):
//! `OpenTranscript` opens the long Session's tab cold again and again,
//! timing each select to the first frame whose rows in view all show
//! their content and to the first present; `Fling` sends a synthetic
//! wheel event a frame through `Window::dispatch_event`, upward from the
//! newest entry, and counts frames, skeleton frames, pages read and the
//! entries the tab held.

use gpui::base::Root;
use gpui::{AsyncApp, Entity, WindowHandle};

use super::Frames;
use super::report::{Phase, Step};
use crate::state::app::AppState;

/// Plays `step`, an `OpenTranscript` or a `Fling`.
#[expect(
    clippy::unimplemented,
    reason = "phase 8 step 0: Builder A measures transcripts"
)]
pub(super) async fn play(
    step: &Step,
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let _ = (step, app, main, frames, cx);
    unimplemented!("phase 8, Builder A")
}
