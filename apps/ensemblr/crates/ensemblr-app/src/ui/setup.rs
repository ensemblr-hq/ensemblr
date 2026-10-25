//! A setup check as the app shows it (phase 15 §1.4, Builder B): its
//! status, its facts, its fixes to copy, open or choose, and Retry. The
//! wizard and Diagnostics (C) and the sidebar footer's popover (B) show
//! checks through [`check_row`]; the app never runs a fix itself.
#![expect(dead_code, reason = "phase 15 step 0: its Builders reach these")]

use ensemblr_core::setup::Check;
use gpui::{AnyElement, App, IntoElement as _};

/// One check's row; `dimmed` for a Harness that is optional because another
/// is ready.
pub(crate) fn check_row(check: &Check, dimmed: bool, cx: &App) -> AnyElement {
    let _ = (check, dimmed, cx);
    gpui::Empty.into_any_element()
}
