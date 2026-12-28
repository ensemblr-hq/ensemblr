//! The icon that keeps the app in reach with no window open: the tray icon
//! on Linux, over `StatusNotifierItem`, and the menu-bar icon on macOS, an
//! `NSStatusItem` with a template image (ADR 0063), both from
//! `ensemblr-desktop`'s tray (Ensemblr ADR 0105).
//!
//! Both offer the same menu, and both ask for attention while a Task waits
//! for the user, to allow something or to answer Claude's Questions: the
//! mark turns the brand's orange and the tooltip says how many Tasks wait.

use ensemblr_desktop::tray::{self as desktop, TrayItem, TraySpec, TrayState};
use ensemblr_lang::Msg;
use gpui::App;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::sync::watch;

use crate::command::UiCommand;
use crate::mark;
use crate::runtime::Io;
use crate::words::{msg, tr_with};

/// What the tray tells the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TrayEvent {
    /// The desktop shows the icon.
    Shown,
    /// The icon couldn't be registered.
    Unavailable(String),
    /// The user clicked the icon or chose an item that opens something.
    Command(UiCommand),
    /// The user chose "Check for Updates".
    CheckForUpdates,
    /// The user chose "Quit".
    Quit,
}

/// The icon's menu, top to bottom: each item's label and what it asks for,
/// and `None` for a separator.
const MENU: [Option<(Msg, TrayEvent)>; 7] = [
    Some((
        msg("app-tray-open"),
        TrayEvent::Command(UiCommand::OpenMain),
    )),
    Some((
        msg("app-tray-quick-panel"),
        TrayEvent::Command(UiCommand::OpenQuickPanel),
    )),
    Some((
        msg("app-tray-new-chat"),
        TrayEvent::Command(UiCommand::NewChat),
    )),
    None,
    Some((
        ensemblr_ui::updates::CHECK_COMMAND,
        TrayEvent::CheckForUpdates,
    )),
    Some((
        msg("app-tray-settings"),
        TrayEvent::Command(UiCommand::OpenSettings),
    )),
    Some((msg("app-tray-quit"), TrayEvent::Quit)),
];

/// What the icon is: the panel knows it as `concierge`.
fn spec() -> TraySpec {
    TraySpec {
        id: "concierge",
        title: "Concierge".to_owned(),
        glyph: mark::cut_out,
        attention_rgb: ensemblr_ui::theme::ATTENTION_TRAY_RGB,
    }
}

/// What the tooltip says while `waiting` Tasks wait for the user, if any
/// do.
fn waiting_note(waiting: usize) -> Option<String> {
    match waiting {
        0 => None,
        waiting => Some(tr_with("app-tray-waiting", &[("count", waiting.into())])),
    }
}

/// The icon, menu and tooltip while `waiting` Tasks wait for the user, each
/// menu item by its place in [`MENU`].
pub(crate) fn state(waiting: usize) -> TrayState {
    let menu = (0_u32..)
        .zip(&MENU)
        .map(|(id, entry)| match entry {
            Some((label, _)) => TrayItem::Action {
                id,
                label: label.get().to_owned(),
                enabled: true,
            },
            None => TrayItem::Separator,
        })
        .collect();
    TrayState {
        menu,
        attention: waiting > 0,
        tooltip: waiting_note(waiting),
    }
}

/// What the app hears for what the icon reported.
fn event(reported: desktop::TrayEvent) -> Option<TrayEvent> {
    match reported {
        desktop::TrayEvent::Shown => Some(TrayEvent::Shown),
        desktop::TrayEvent::Unavailable(reason) => Some(TrayEvent::Unavailable(reason)),
        desktop::TrayEvent::Activated => Some(TrayEvent::Command(UiCommand::OpenMain)),
        desktop::TrayEvent::Picked(id) => usize::try_from(id)
            .ok()
            .and_then(|id| MENU.get(id))
            .and_then(|entry| entry.as_ref())
            .map(|(_, event)| event.clone()),
    }
}

/// Starts the tray icon and hands back what it reports. It asks for
/// attention while `waiting`, how many Tasks wait for the user, isn't 0.
pub(crate) fn start(
    io: &Io,
    waiting: watch::Receiver<usize>,
    cx: &mut App,
) -> UnboundedReceiver<TrayEvent> {
    let (shown, showing) = watch::channel(state(*waiting.borrow()));
    let (reported, icon) = desktop::start(spec(), showing, cx);
    io.forward(move |events| async move {
        // The icon stays up until the runtime stops.
        tokio::join!(icon, relay(waiting, shown, reported, events));
    })
}

/// Puts what the icon shows while `waiting` Tasks wait into `shown`, if it
/// differs from what shows now: after a count changes or the language does.
fn show(shown: &watch::Sender<TrayState>, waiting: usize) {
    let next = state(waiting);
    shown.send_if_modified(|now| {
        let changed = *now != next;
        if changed {
            *now = next;
        }
        changed
    });
}

/// Keeps the icon showing how many Tasks wait, and hands on what it
/// reports, until the app stops listening.
async fn relay(
    mut waiting: watch::Receiver<usize>,
    shown: watch::Sender<TrayState>,
    mut reported: UnboundedReceiver<desktop::TrayEvent>,
    events: UnboundedSender<TrayEvent>,
) {
    let mut following = true;
    loop {
        tokio::select! {
            changed = waiting.changed(), if following => {
                if changed.is_err() {
                    // The icon keeps what it shows.
                    following = false;
                    continue;
                }
                show(&shown, *waiting.borrow_and_update());
            }
            () = crate::language::changed() => show(&shown, *waiting.borrow()),
            report = reported.recv() => {
                let Some(report) = report else { return };
                if let Some(event) = event(report)
                    && events.send(event).is_err()
                {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tooltip_says_how_many_tasks_wait() {
        assert_eq!(waiting_note(0), None);
        assert_eq!(waiting_note(1).as_deref(), Some("A Task needs you"));
        assert_eq!(waiting_note(3).as_deref(), Some("3 Tasks need you"));
    }

    #[test]
    fn the_menu_opens_the_app_and_ends_with_quit() {
        let labels: Vec<&str> = MENU
            .iter()
            .flatten()
            .map(|(label, _)| label.get())
            .collect();
        assert_eq!(
            labels,
            [
                "Open Concierge",
                "Quick panel",
                "New Chat",
                "Check for Updates",
                "Settings\u{2026}",
                "Quit"
            ]
        );
        assert_eq!(
            MENU.last(),
            Some(&Some((msg("app-tray-quit"), TrayEvent::Quit)))
        );
    }

    #[test]
    fn each_item_picked_asks_for_what_the_menu_says() {
        let shown = state(0);

        assert_eq!(shown.menu.len(), MENU.len());
        assert_eq!(shown.menu[3], TrayItem::Separator);
        for item in &shown.menu {
            if let TrayItem::Action { id, label, .. } = item {
                let (expected_label, expected) =
                    MENU[usize::try_from(*id).unwrap()].clone().unwrap();
                assert_eq!(label, expected_label.get());
                assert_eq!(event(desktop::TrayEvent::Picked(*id)), Some(expected));
            }
        }
        assert_eq!(event(desktop::TrayEvent::Picked(3)), None);
        assert_eq!(
            event(desktop::TrayEvent::Activated),
            Some(TrayEvent::Command(UiCommand::OpenMain))
        );
    }

    #[test]
    fn the_icon_asks_for_attention_while_tasks_wait() {
        assert!(!state(0).attention);
        let waiting = state(2);
        assert!(waiting.attention);
        assert_eq!(waiting.tooltip.as_deref(), Some("2 Tasks need you"));
    }
}
