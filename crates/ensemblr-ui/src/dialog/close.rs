//! Closing one dialog and no other. gpui-component only closes the newest
//! dialog, so work that ends while another is above waits until its own is
//! the newest again. The dialog layer builds every dialog bottom to top each
//! time it draws, so the one built last is the top one.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use gpui::{App, Window, WindowId};
use gpui_component::WindowExt as _;

use super::place::Spot;

thread_local! {
    /// The dialog built last in each window: the top one, or one leaving above it.
    static TOP: RefCell<HashMap<WindowId, Spot>> = RefCell::new(HashMap::new());
    /// The dialogs waiting to close once they are on top.
    static WAITING: RefCell<HashSet<Spot>> = RefCell::new(HashSet::new());
}

/// One dialog [`super::open`] or [`super::open_alert`] made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened(Spot);

impl Opened {
    /// Closes this dialog of `window` through `cx`: at once when it is the
    /// top one, else as soon as those above it are gone.
    pub fn close(self, window: &mut Window, cx: &mut App) {
        WAITING.with_borrow_mut(|waiting| waiting.insert(self.0));
        close_if_top(self.0, window, cx);
    }
}

/// The dialog opened last.
#[must_use]
pub fn newest() -> Opened {
    Opened(Spot::newest())
}

/// Records `spot` as the top dialog of `window`: it has just opened.
pub(super) fn opened(spot: Spot, window: &Window) {
    let id = window.window_handle().window_id();
    TOP.with_borrow_mut(|top| top.insert(id, spot));
}

/// Records that `spot`'s dialog was built in `window`, and closes it after
/// this draw when it was waiting and turns out to be the top one.
pub(super) fn built(spot: Spot, window: &mut Window, cx: &mut App) {
    opened(spot, window);
    if WAITING.with_borrow(|waiting| waiting.contains(&spot)) {
        window.defer(cx, move |window, cx| close_if_top(spot, window, cx));
    }
}

/// Closes `spot`'s dialog of `window` through `cx` if it is waiting and on top.
fn close_if_top(spot: Spot, window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let on_top = TOP.with_borrow(|top| top.get(&id) == Some(&spot));
    if on_top && WAITING.with_borrow_mut(|waiting| waiting.remove(&spot)) {
        window.close_dialog(cx);
    }
}
