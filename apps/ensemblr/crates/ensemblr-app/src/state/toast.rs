//! The one way to put up a toast. GPUI takes a window out of its table
//! while it updates it, so a toast pushed through the window's handle from
//! inside that update finds no window and is lost. [`push`] waits for the
//! window to be free, so it works from a click as from an `await`.

use gpui::{AnyWindowHandle, App};
use gpui_component::WindowExt as _;
use gpui_component::notification::Notification;

/// `note`, in a toast in `window` once the window is free; a closed window
/// hears nothing.
pub(crate) fn push(window: AnyWindowHandle, note: impl Into<Notification>, cx: &mut App) {
    let note = note.into();
    cx.defer(move |cx| {
        let _closed = window.update(cx, |_, window, cx| window.push_notification(note, cx));
    });
}

/// Puts `text` on the clipboard and says so: every Copy action's feedback.
pub(crate) fn copy(window: AnyWindowHandle, text: String, cx: &mut App) {
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
    info(window, crate::strings::shell::COPIED, cx);
}

/// `text` as information.
pub(crate) fn info(window: AnyWindowHandle, text: impl Into<gpui::SharedString>, cx: &mut App) {
    push(window, Notification::info(text.into()), cx);
}

/// A refusal from the daemon as a failure toast: its words, and under them
/// the command it asks for in the command chip, when it asks for one.
///
/// `error` is the request's failure. Returns the toast.
pub(crate) fn refusal(error: &ensemblr_client::ClientError) -> Notification {
    refusal_on(error, None)
}

/// [`refusal`], worded for `forge`, the forge of the Project the request
/// was about, where the caller knows it.
///
/// `error` is the request's failure. Returns the toast.
pub(crate) fn refusal_on(
    error: &ensemblr_client::ClientError,
    forge: Option<ensemblr_core::forge::Forge>,
) -> Notification {
    let note = Notification::error(crate::strings::failures::of_on(error, forge));
    match crate::strings::failures::command(error) {
        Some(command) => note.content(move |_, _, cx| {
            ensemblr_ui::parts::command_chip("toast-command", command.clone(), cx)
        }),
        None => note,
    }
}

/// `text` as a failure.
pub(crate) fn error(window: AnyWindowHandle, text: impl Into<gpui::SharedString>, cx: &mut App) {
    push(window, Notification::error(text.into()), cx);
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};
    use gpui_component::WindowExt as _;

    #[gpui::test]
    fn a_toast_pushed_while_its_window_updates_still_shows(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        window.update(|window, cx| super::info(window.window_handle(), "Copied", cx));
        window.run_until_parked();
        let shown = window.update(|window, cx| window.notifications(cx).len());
        assert_eq!(shown, 1);
    }
}
