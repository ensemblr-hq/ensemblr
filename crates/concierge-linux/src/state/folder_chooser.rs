//! Asks the user for a Folder through the desktop's file chooser.
//!
//! GPUI opens it over the XDG file chooser portal with `ashpd`, parented to
//! the active window. Its own `ashpd` runs on `async-io`; a second copy on
//! tokio would switch GPUI's D-Bus calls to tokio too, so the UI goes
//! through GPUI's chooser rather than calling the portal itself.

use std::future::Future;
use std::path::PathBuf;

use gpui::{App, PathPromptOptions};

/// What the chooser's confirm button says.
const CONFIRM: &str = "Attach";

/// What the UI says when the chooser can't open. GPUI's own error is for the
/// log: it names portal internals the user can't act on.
const UNAVAILABLE: &str = "Concierge couldn't open a file chooser. Install an XDG desktop portal \
     that has one, such as xdg-desktop-portal-gtk or xdg-desktop-portal-kde.";

/// Opens the file chooser for one Folder. Resolves to the Folder, to
/// `Ok(None)` when the user cancelled, or to what to tell the user when the
/// chooser couldn't open, such as on a desktop without the file chooser
/// portal.
pub(crate) fn choose_folder(
    cx: &App,
) -> impl Future<Output = Result<Option<PathBuf>, String>> + use<> {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(CONFIRM.into()),
    });
    async move {
        match chosen.await {
            Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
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
