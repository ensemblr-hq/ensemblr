//! Asks the user for a Folder, or for files to attach to a message, through
//! the system's file chooser.
//!
//! GPUI opens it: an open panel on macOS, and on Linux the XDG file chooser
//! portal through `ashpd`, parented to the active window. GPUI's own
//! `ashpd` runs on `async-io`; a second copy on tokio would switch GPUI's
//! D-Bus calls to tokio too, so the UI goes through GPUI's chooser rather
//! than calling the portal itself.

use std::future::Future;
use std::path::PathBuf;

use gpui::{App, PathPromptOptions};

/// What the chooser's confirm button says.
const CONFIRM: &str = "Attach";

/// What the UI says when the chooser can't open. GPUI's own error is for the
/// log: it names portal internals the user can't act on.
#[cfg(target_os = "linux")]
const UNAVAILABLE: &str = "Concierge couldn't open a file chooser. Install an XDG desktop portal \
     that has one, such as xdg-desktop-portal-gtk or xdg-desktop-portal-kde.";

/// What the UI says when the open panel can't open.
#[cfg(target_os = "macos")]
const UNAVAILABLE: &str = "Concierge couldn't open a file chooser.";

/// Opens the file chooser for one Folder. Resolves to the Folder, to
/// `Ok(None)` when the user cancelled, or to what to tell the user when the
/// chooser couldn't open, such as on a Linux desktop without the file
/// chooser portal.
pub(crate) fn choose_folder(
    cx: &App,
) -> impl Future<Output = Result<Option<PathBuf>, String>> + use<> {
    let chosen = choose(cx, false);
    async move { Ok(chosen.await?.and_then(|paths| paths.into_iter().next())) }
}

/// Opens the file chooser for any number of files, the Attachments of a
/// message. Resolves to them, to an empty list when the user cancelled, or
/// to what to tell the user when the chooser couldn't open.
pub(crate) fn choose_files(cx: &App) -> impl Future<Output = Result<Vec<PathBuf>, String>> + use<> {
    let chosen = choose(cx, true);
    async move { Ok(chosen.await?.unwrap_or_default()) }
}

/// Opens the chooser for files, several of them, or else for one directory.
fn choose(
    cx: &App,
    files: bool,
) -> impl Future<Output = Result<Option<Vec<PathBuf>>, String>> + use<> {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files,
        directories: !files,
        multiple: files,
        prompt: Some(CONFIRM.into()),
    });
    async move {
        match chosen.await {
            Ok(Ok(paths)) => Ok(paths),
            Ok(Err(error)) => {
                tracing::warn!(
                    error = format!("{error:#}"),
                    "couldn't open the file chooser"
                );
                Err(UNAVAILABLE.to_owned())
            }
            // GPUI dropped the request, as when the app is quitting.
            Err(_dropped) => Ok(None),
        }
    }
}
