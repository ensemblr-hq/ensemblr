//! Typing into the composer (phase 8, Builder C; the plan's §4): the
//! visible Workspace's open tab streams on screen while synthetic keys go
//! into its composer at `keys_per_s`, after `prefill_chars` in the draft,
//! each timed from dispatch to the present of the frame that shows it,
//! from the window's input latency histogram, as the sidebar filter's
//! typing step is.

use gpui::base::Root;
use gpui::{AsyncApp, WindowHandle};

use super::report::{Phase, Step};

/// Plays `step`, a `ComposerTyping`.
#[expect(
    clippy::unimplemented,
    reason = "phase 8 step 0: Builder C measures typing"
)]
pub(super) async fn play(
    step: &Step,
    main: WindowHandle<Root>,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let _ = (step, main, cx);
    unimplemented!("phase 8, Builder C")
}
