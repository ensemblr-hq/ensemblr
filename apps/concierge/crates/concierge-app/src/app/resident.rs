//! How Concierge keeps running in the background on macOS (ADR 0063), as it
//! does with the tray icon on KDE (ADR 0020): Quit's shortcut, ⌘Q until the
//! user picks another, closes its windows rather than ending it, and its
//! Dock icon shows only while the Main window is open. The menu-bar icon's
//! Quit is what ends it. On Linux, Quit's shortcut ends the app.

#[cfg(target_os = "macos")]
use gpui::ActivationPolicy;
use gpui::App;

use super::{Concierge, close_quick_panel};
use crate::model::selection::Switch;
#[cfg(target_os = "macos")]
use crate::model::status::dock_icon;

/// Keeps macOS's Close All Windows resident, deferring an update only on Linux Quit.
/// The deferred macOS callback avoids borrowing a window that is dispatching a key.
pub(super) fn quit(cx: &mut App) {
    if cfg!(target_os = "macos") {
        cx.defer(close_windows);
    } else {
        super::quit_explicit(cx);
    }
}

/// Closes the Quick panel, the Share picker and the Main window. Computer
/// use's prompts and overlay stay: they belong to a Task at work.
fn close_windows(cx: &mut App) {
    close_quick_panel(cx);
    close_share_picker(cx);
    close_main_window(cx);
}

/// Closes the Share picker, if it is open.
pub(super) fn close_share_picker(cx: &mut App) {
    if let Some((picker, _)) = cx.global_mut::<Concierge>().share_picker.take() {
        // A window already gone needs no closing.
        let _gone = picker.update(cx, |_, window, _| window.remove_window());
    }
}

/// Closes the Main window, if it is open. It asks first while the editor
/// holds unsaved edits, as its close button does, and comes forward so the
/// user sees the question.
pub(super) fn close_main_window(cx: &mut App) {
    let concierge = cx.global::<Concierge>();
    let (Some(main), app) = (concierge.main_window, concierge.app.clone()) else {
        return;
    };
    let _gone = main.update(cx, |_, window, cx| {
        if app.update(cx, |app, cx| app.leave(Switch::CloseWindow, cx)) {
            window.remove_window();
        } else {
            window.activate_window();
        }
    });
}

/// Shows the Dock icon while the Main window is open, and takes it away
/// once the window closes while the menu-bar icon can bring Concierge back.
#[cfg(target_os = "macos")]
pub(super) fn follow_dock(cx: &mut App) {
    let concierge = cx.global::<Concierge>();
    let shown = dock_icon(
        concierge.main_window.is_some(),
        concierge.app.read(cx).tray(),
    );
    cx.set_activation_policy(if shown {
        ActivationPolicy::Regular
    } else {
        ActivationPolicy::Accessory
    });
}
