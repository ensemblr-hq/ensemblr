//! The menu-bar icon on macOS: an `NSStatusItem` through `tray-icon`
//! (Concierge ADR 0063).
//!
//! The glyph is a template image, so AppKit draws it in the menu bar's own
//! colour, light or dark. While something needs the user it takes the
//! app's attention colour instead, which a template can't be. Clicking it
//! opens its menu, as every menu-bar icon does.
//!
//! AppKit owns the status item, so it lives on the main thread for as long
//! as the app does, in a GPUI global.

use gpui::{App, AsyncApp, Global};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use tokio::sync::watch;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use super::{TrayEvent, TrayItem, TraySpec, TrayState};

/// The icon's side in pixels: the menu bar's 22 points at twice the scale,
/// which AppKit draws at 22 points.
const ICON_SIZE: u32 = 44;

/// How much of the side the glyph leaves clear on every side, so it is
/// about 16 points tall, the weight of the system's own menu-bar items.
const ICON_MARGIN: f64 = 3. / 22.;

/// The status item, kept for as long as the app runs.
struct StatusItem(TrayIcon);

impl Global for StatusItem {}

/// Puts the icon in the menu bar and hands back what it reports. Call it on
/// the main thread, once.
pub(super) fn start(
    spec: TraySpec,
    mut state: watch::Receiver<TrayState>,
    cx: &mut App,
) -> UnboundedReceiver<TrayEvent> {
    let (events, received) = mpsc::unbounded_channel();
    let first = state.borrow_and_update().clone();
    let built = menu(&first.menu).and_then(|menu| {
        let icon = icon(spec.glyph, None)?;
        TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon_templated(icon)
            .with_tooltip(&spec.title)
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
    tracing::info!(id = spec.id, "the menu-bar icon is up");
    let _gone = events.send(TrayEvent::Shown);
    let chosen = events.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if let Ok(id) = event.id.0.parse() {
            // The app quitting closes the channel; the icon goes with it.
            let _gone = chosen.send(TrayEvent::Picked(id));
        }
    }));
    cx.set_global(StatusItem(tray));
    cx.spawn(async move |cx| follow(spec, first, state, cx).await)
        .detach();
    received
}

/// Tells the app the icon couldn't be put up, and why.
fn unavailable(events: &UnboundedSender<TrayEvent>, error: &str) {
    tracing::warn!(%error, "couldn't put up the menu-bar icon");
    let _gone = events.send(TrayEvent::Unavailable(error.to_owned()));
}

/// The icon's menu; each item's id is the app's, so a pick names it.
fn menu(items: &[TrayItem]) -> Result<Menu, String> {
    let menu = Menu::new();
    for item in items {
        let appended = match item {
            TrayItem::Action { id, label, enabled } => menu.append(&MenuItem::with_id(
                MenuId::new(id.to_string()),
                label,
                *enabled,
                None,
            )),
            TrayItem::Separator => menu.append(&PredefinedMenuItem::separator()),
        };
        appended.map_err(|error| error.to_string())?;
    }
    Ok(menu)
}

/// The glyph, black where it covers and clear elsewhere, for a template
/// image; or in `colour` when the menu bar shouldn't recolour it.
fn icon(glyph: fn(u32, f64) -> Vec<u8>, colour: Option<[u8; 3]>) -> Result<Icon, String> {
    let [red, green, blue] = colour.unwrap_or_default();
    let rgba = glyph(ICON_SIZE, ICON_MARGIN)
        .into_iter()
        .flat_map(|alpha| [red, green, blue, alpha])
        .collect();
    Icon::from_rgba(rgba, ICON_SIZE, ICON_SIZE).map_err(|error| error.to_string())
}

/// Keeps the icon showing what `state` holds, for as long as the app sends
/// it. `shown` is what the icon was built with.
async fn follow(
    spec: TraySpec,
    shown: TrayState,
    mut state: watch::Receiver<TrayState>,
    cx: &mut AsyncApp,
) {
    let mut menu_shown = shown.menu.clone();
    let mut now = shown;
    loop {
        cx.update(|cx| show(&spec, &now, &mut menu_shown, cx));
        if state.changed().await.is_err() {
            return;
        }
        now = state.borrow_and_update().clone();
    }
}

/// Shows `now` on the icon; rebuilds its menu only when that changed from
/// `menu_shown`.
fn show(spec: &TraySpec, now: &TrayState, menu_shown: &mut Vec<TrayItem>, cx: &App) {
    let Some(StatusItem(tray)) = cx.try_global::<StatusItem>() else {
        return;
    };
    let colour = now.attention.then_some(spec.attention_rgb);
    let changed = icon(spec.glyph, colour).and_then(|icon| {
        if now.attention {
            tray.set_icon(Some(icon))
        } else {
            tray.set_icon_templated(Some(icon))
        }
        .map_err(|error| error.to_string())
    });
    if let Err(error) = changed {
        tracing::debug!(%error, "the menu-bar icon can't show what needs the user");
    }
    let tooltip = now.tooltip.as_ref().map_or_else(
        || spec.title.clone(),
        |note| format!("{}: {note}", spec.title),
    );
    if let Err(error) = tray.set_tooltip(Some(tooltip)) {
        tracing::debug!(%error, "the menu-bar icon's tooltip can't change");
    }
    if *menu_shown != now.menu {
        match menu(&now.menu) {
            Ok(menu) => {
                tray.set_menu(Some(Box::new(menu)));
                menu_shown.clone_from(&now.menu);
            }
            Err(error) => tracing::debug!(%error, "the menu-bar icon's menu can't change"),
        }
    }
}
