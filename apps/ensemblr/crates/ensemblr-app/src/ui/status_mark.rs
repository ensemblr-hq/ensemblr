//! The 12 px mark a row, a card, a tab and the landing card show (phase 7,
//! Builder B; the design language, §2.3): a shape per state, so colour is
//! never the only cue, and the working arc, synced at 8 frames a second so
//! fifty marks cost one redraw (ADR 0108). It honours reduced motion.

use ensemblr_core::activity::Mark;
use gpui::{App, IntoElement};

/// `mark`, drawn.
///
/// Phase 7 step 0 draws nothing; Builder B draws the five shapes.
pub(crate) fn status_mark(mark: Mark, cx: &App) -> impl IntoElement {
    let _ = (mark, cx);
    gpui::Empty
}
