//! Opening at login (phase 7 §2.8; Concierge ADR 0081): off by default,
//! an XDG autostart entry that starts the app hidden on Linux, and the
//! main app's login item on macOS, which opens nothing until phase 18
//! bundles the app. The `OpenAtLogin` command toggles it until phase 15's
//! Settings, and the menu bar's check mark follows what the system says.

use std::sync::Arc;

use ensemblr_desktop::login::{LoginItems, OpenAtLogin};
use gpui::{App, AppContext as _};

use super::Ensemblr;
#[cfg(target_os = "macos")]
use super::window;
use crate::command;
#[cfg(target_os = "linux")]
use crate::strings;

/// This build's login item: an XDG autostart entry that starts it hidden on
/// Linux, the main app's login item on macOS (which opens nothing until
/// the app has a bundle, phase 18).
#[cfg_attr(
    target_os = "macos",
    expect(
        clippy::unnecessary_wraps,
        reason = "Linux may have no autostart folder to keep an entry in"
    )
)]
pub(super) fn items() -> Option<Arc<dyn LoginItems>> {
    #[cfg(target_os = "linux")]
    {
        use ensemblr_desktop::login::xdg::{self, XdgAutostart};
        let program = std::env::current_exe()
            .inspect_err(|error| tracing::warn!(%error, "no path to start at login"))
            .ok()?;
        let entry = xdg::directory()?.join(format!("{}.desktop", super::window::APP_ID));
        let contents = xdg::entry(strings::tray::APP_NAME, &program, &["--hidden"])
            .inspect_err(|error| tracing::warn!(%error, "no autostart entry"))
            .ok()?;
        Some(Arc::new(XdgAutostart::new(entry, contents)))
    }
    #[cfg(target_os = "macos")]
    {
        Some(Arc::new(
            ensemblr_desktop::login::main_app::MainAppItem::new(window::APP_ID),
        ))
    }
}

/// Whether the app opens at login, as the system last said, for Settings
/// → General (phase 15); nothing decides it where the start made no
/// login item (snapshots, tests).
pub(crate) fn state(cx: &App) -> OpenAtLogin {
    cx.try_global::<Ensemblr>()
        .map_or(OpenAtLogin::NOTHING, |ensemblr| ensemblr.open_at_login)
}

/// Reads whether the app opens at login, off the main thread, and checks
/// the menu item to match.
pub(super) fn read(cx: &mut App) {
    let Some(login) = cx.global::<Ensemblr>().login.clone() else {
        return;
    };
    let read = cx.background_spawn(async move { login.read() });
    cx.spawn(async move |cx| {
        let read = read.await;
        cx.update(|cx| opened(read, cx));
    })
    .detach();
}

/// Turns opening at login on or off, where the app decides that.
pub(super) fn toggle(cx: &mut App) {
    let ensemblr = cx.global::<Ensemblr>();
    let Some(login) = ensemblr.login.clone() else {
        return;
    };
    if !ensemblr.open_at_login.switchable() {
        tracing::info!(decided_by = ?ensemblr.open_at_login.decided_by, "Ensemblr doesn't decide whether it opens at login here");
        return;
    }
    let on = !ensemblr.open_at_login.on;
    let set = cx.background_spawn(async move { login.set(on) });
    cx.spawn(async move |cx| {
        let set = set.await;
        cx.update(|cx| opened(set, cx));
    })
    .detach();
}

/// Keeps what the system said about opening at login, and the menu bar's
/// check mark with it.
fn opened(said: Result<OpenAtLogin, String>, cx: &mut App) {
    match said {
        Ok(now) => {
            cx.global_mut::<Ensemblr>().open_at_login = now;
            command::menus::set_menu_bar(now.on, cx);
            // Settings → General shows it too (phase 15).
            cx.refresh_windows();
        }
        Err(error) => {
            tracing::warn!(%error, "couldn't read or change whether Ensemblr opens at login");
        }
    }
}
