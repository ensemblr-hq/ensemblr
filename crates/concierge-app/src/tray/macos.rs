//! The menu-bar icon on macOS: an `NSStatusItem` through `tray-icon` (ADR
//! 0063).
//!
//! The mark is a template image, so AppKit draws it in the menu bar's own
//! colour, light or dark. While Tasks wait for the user it turns the brand's
//! orange instead, which a template can't be. Clicking it opens its menu, as
//! every menu-bar icon does.
//!
//! AppKit owns the status item, so it lives on the main thread for as long
//! as the app does, in a GPUI global.

use gpui::{App, AsyncApp, Global};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::sync::watch;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use super::{ATTENTION_RGB, MENU, TrayEvent, waiting_note};
use crate::mark;
use crate::runtime::Io;

/// The icon's side in pixels: the menu bar's 22 points at twice the scale,
/// which AppKit draws at 22 points.
const ICON_SIZE: u32 = 44;

/// How much of the side the mark leaves clear on every side, so it is about
/// 16 points tall, the weight of the system's own menu-bar items.
const ICON_MARGIN: f64 = 3. / 22.;

/// What the menu bar's tooltip says over the icon.
const TITLE: &str = "Concierge";

/// The status item, kept for as long as the app runs.
struct StatusItem(TrayIcon);

impl Global for StatusItem {}

/// Puts the icon in the menu bar and hands back what it reports. Call it on
/// the main thread, once.
pub(crate) fn start(
    _io: &Io,
    waiting: watch::Receiver<usize>,
    cx: &mut App,
) -> UnboundedReceiver<TrayEvent> {
    let (events, received) = mpsc::unbounded_channel();
    let (menu, items) = match menu() {
        Ok(built) => built,
        Err(error) => {
            unavailable(&events, &error);
            return received;
        }
    };
    let built = icon(None).and_then(|icon| {
        TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon_templated(icon)
            .with_tooltip(TITLE)
            .build()
            .map_err(|error| error.to_string())
    });
    let tray = match built {
        Ok(tray) => tray,
        Err(error) => {
            unavailable(&events, &error);
            return received;
        }
    };
    tracing::info!("the menu-bar icon is up");
    let _gone = events.send(TrayEvent::Shown);
    let chosen = events.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if let Some((_, picked)) = items.iter().find(|(id, _)| *id == event.id) {
            // The app quitting closes the channel; the icon goes with it.
            let _gone = chosen.send(picked.clone());
        }
    }));
    cx.set_global(StatusItem(tray));
    cx.spawn(async move |cx| follow_waiting(waiting, cx).await)
        .detach();
    received
}

/// Tells the app the icon couldn't be put up, and why.
fn unavailable(events: &UnboundedSender<TrayEvent>, error: &str) {
    tracing::warn!(%error, "couldn't put up the menu-bar icon");
    let _gone = events.send(TrayEvent::Unavailable(error.to_owned()));
}

/// The icon's menu, and what each of its items asks for by the item's id.
fn menu() -> Result<(Menu, Vec<(MenuId, TrayEvent)>), String> {
    let menu = Menu::new();
    let mut items = Vec::new();
    for entry in MENU {
        let appended = match entry {
            Some((label, event)) => {
                let item = MenuItem::new(label, true, None);
                items.push((item.id().clone(), event));
                menu.append(&item)
            }
            None => menu.append(&PredefinedMenuItem::separator()),
        };
        appended.map_err(|error| error.to_string())?;
    }
    Ok((menu, items))
}

/// The mark, black where it covers and clear elsewhere, for a template
/// image; or in `colour` when the menu bar shouldn't recolour it.
fn icon(colour: Option<[u8; 3]>) -> Result<Icon, String> {
    let [red, green, blue] = colour.unwrap_or_default();
    let rgba = mark::cut_out(ICON_SIZE, ICON_MARGIN)
        .into_iter()
        .flat_map(|alpha| [red, green, blue, alpha])
        .collect();
    Icon::from_rgba(rgba, ICON_SIZE, ICON_SIZE).map_err(|error| error.to_string())
}

/// Keeps the icon asking for attention while Tasks wait for the user, for as
/// long as the app reports how many do.
async fn follow_waiting(mut waiting: watch::Receiver<usize>, cx: &mut AsyncApp) {
    loop {
        let count = *waiting.borrow_and_update();
        cx.update(|cx| show_waiting(count, cx));
        if waiting.changed().await.is_err() {
            return;
        }
    }
}

/// Shows on the icon that `count` Tasks wait for the user.
fn show_waiting(count: usize, cx: &App) {
    let Some(StatusItem(tray)) = cx.try_global::<StatusItem>() else {
        return;
    };
    let waiting = count > 0;
    let colour = waiting.then_some(ATTENTION_RGB);
    let changed = icon(colour).and_then(|icon| {
        if waiting {
            tray.set_icon(Some(icon))
        } else {
            tray.set_icon_templated(Some(icon))
        }
        .map_err(|error| error.to_string())
    });
    if let Err(error) = changed {
        tracing::debug!(%error, "the menu-bar icon can't show the Tasks that wait");
    }
    let tooltip =
        waiting_note(count).map_or_else(|| TITLE.to_owned(), |note| format!("{TITLE}: {note}"));
    if let Err(error) = tray.set_tooltip(Some(tooltip)) {
        tracing::debug!(%error, "the menu-bar icon's tooltip can't change");
    }
}
