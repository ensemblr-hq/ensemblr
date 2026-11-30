//! Opening at login (phase 7 §2.8; Concierge ADR 0081): off by default,
//! an XDG autostart entry that starts the app hidden on Linux, and the
//! main app's login item on macOS, whose login launch stays resident with
//! no window. Where a Nix configuration starts the app, it decides instead
//! (ADR 0143). The `OpenAtLogin` command toggles it, and the menu bar's
//! check mark follows what the system says.

use std::sync::Arc;

use ensemblr_core::product::Product;
use ensemblr_desktop::login::nix::{NixAutostart, NixOr};
use ensemblr_desktop::login::{LoginItems, OpenAtLogin};
use gpui::{App, AppContext as _};

use super::Ensemblr;
#[cfg(target_os = "macos")]
use super::window;
use crate::command;
#[cfg(target_os = "linux")]
use crate::strings;

/// This build's login item: an XDG autostart entry that starts it hidden on
/// Linux, the main app's login item on macOS, unless Nix starts it.
pub(super) fn items() -> Option<Arc<dyn LoginItems>> {
    if !Product::built().is_release_build() {
        return None;
    }
    #[cfg(target_os = "macos")]
    if !ensemblr_desktop::login::main_app::from_bundle(window::APP_ID) {
        return None;
    }
    #[cfg(target_os = "linux")]
    {
        use ensemblr_desktop::login::xdg::{self, XdgAutostart};
        let (program, arguments) = login_command()?;
        let arguments = arguments.iter().map(String::as_str).collect::<Vec<_>>();
        let entry = xdg::directory()?.join(format!("{}.desktop", super::window::APP_ID));
        let contents = xdg::entry(strings::tray::APP_NAME, &program, &arguments)
            .inspect_err(|error| tracing::warn!(%error, "no autostart entry"))
            .ok()?;
        Some(Arc::new(NixOr::new(
            nix(),
            XdgAutostart::new(entry, contents),
        )))
    }
    #[cfg(target_os = "macos")]
    {
        Some(Arc::new(NixOr::new(
            nix(),
            ensemblr_desktop::login::main_app::MainAppItem::new(window::APP_ID),
        )))
    }
}

/// Returns the hidden login command for the current executable and AppImage environment.
#[cfg(target_os = "linux")]
fn login_command() -> Option<(std::path::PathBuf, Vec<String>)> {
    let exe = std::env::current_exe()
        .inspect_err(
            |error| tracing::warn!(%error, "could not locate the app executable for login"),
        )
        .ok();
    login_command_for(
        exe,
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
    )
}

/// Starts `exe` hidden, or starts the AppImage named by `image` if `exe` is
/// inside `appdir` or its path could not be resolved. Preserves unpacking and keeps the shared copy only if
/// the running image is unpacked. Returns no command for an unpacked image
/// whose path cannot appear as an Exec argument.
#[cfg(target_os = "linux")]
fn login_command_for(
    exe: Option<std::path::PathBuf>,
    image: Option<std::ffi::OsString>,
    appdir: Option<std::ffi::OsString>,
) -> Option<(std::path::PathBuf, Vec<String>)> {
    use ensemblr_core::appimage::{EXTRACT_AND_RUN, NO_CLEANUP, is_extracted, launcher};

    let unpacked = is_extracted(appdir.as_deref());
    let Some(image) = launcher(exe.as_deref(), image, appdir) else {
        return Some((exe?, vec!["--hidden".to_owned()]));
    };
    if !unpacked {
        return Some((image, vec!["--hidden".to_owned()]));
    }
    let image = image.to_str().or_else(|| {
        tracing::warn!(path = %image.display(), "the AppImage's path isn't UTF-8");
        None
    })?;
    Some((
        std::path::PathBuf::from("env"),
        vec![
            format!("{EXTRACT_AND_RUN}=1"),
            format!("{NO_CLEANUP}=1"),
            image.to_owned(),
            "--hidden".to_owned(),
        ],
    ))
}

/// Where this channel's Nix module would start it: `<service>-ui.service`,
/// as `nix/ensemblr-home-manager.nix` names it.
fn nix() -> NixAutostart {
    let service = Product::built().channel.spec().service_name;
    NixAutostart::new(&format!("{service}-ui.service"))
}

/// Whether the app opens at login, as the system last said, for Settings
/// → General (phase 15); nothing decides it where the start made no
/// login item (snapshots, tests).
pub(crate) fn state(cx: &App) -> OpenAtLogin {
    if let Some(ensemblr) = cx.try_global::<Ensemblr>() {
        return ensemblr.open_at_login;
    }
    #[cfg(any(test, feature = "ui-snapshots"))]
    if let Some(shown) = cx.try_global::<Shown>() {
        return shown.0;
    }
    OpenAtLogin::NOTHING
}

/// What Settings shows in a scene, which starts no app to ask the system.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) struct Shown(pub(crate) OpenAtLogin);

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for Shown {}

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

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::login_command_for;
    use std::path::PathBuf;

    /// Checks the command and arguments written for each AppImage mode.
    #[test]
    fn login_keeps_the_current_appimage_mode() {
        let image = "/home/me/Ensemblr.AppImage";
        assert_eq!(
            login_command_for(
                None,
                Some(image.into()),
                Some("/tmp/.mount_ensemblr".into()),
            ),
            Some((PathBuf::from(image), vec!["--hidden".to_owned()])),
        );
        assert_eq!(
            login_command_for(
                Some("/tmp/appimage_extracted_123/usr/bin/ensemblr-app".into()),
                Some(image.into()),
                Some("/tmp/appimage_extracted_123".into()),
            ),
            Some((
                PathBuf::from("env"),
                [
                    "APPIMAGE_EXTRACT_AND_RUN=1",
                    "NO_CLEANUP=1",
                    image,
                    "--hidden"
                ]
                .map(str::to_owned)
                .to_vec(),
            )),
        );
    }
}
