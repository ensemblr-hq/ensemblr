//! The shortcut reference (phase 15 §1.8, Builder B): every command's and
//! binding's keys from the table, by scope, filtered, read-only. The ⌘/
//! dialog and Settings → Shortcuts (C) show the same [`table`].
#![expect(dead_code, reason = "phase 15 step 0: its Builders reach these")]

use gpui::{AnyElement, App, IntoElement as _, Window};

/// The reference, filtered by `filter`.
pub(crate) fn table(filter: &str, window: &mut Window, cx: &mut App) -> AnyElement {
    let _ = (filter, window, cx);
    gpui::Empty.into_any_element()
}
