//! Opens the files a Task shows, and its directories, in the system's own
//! apps, and shows a file selected in its folder: through `xdg-open`, the
//! XDG portals and the file manager on Linux, through `NSWorkspace` and
//! Finder on macOS.
//!
//! Claude made most of these files, so Open never hands the system one it
//! may run: on both platforms it looks at the file first, and
//! [`Opening`](concierge_core::Opening) sends a program, a script or a
//! launcher to its folder instead. Open with… lets the user pick the app.
//!
//! [`prepare`] runs on the UI thread, for what only it can do: name the
//! window a dialog belongs to, or ask which app. [`perform`] runs on the
//! tokio runtime.

use std::path::PathBuf;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

pub(crate) use platform::{DesktopError, Parent, perform, prepare};

/// What the user asked the system to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// Opens a file in the app the system picks for it, or shows it in its
    /// folder when that app may run it. A directory opens in the file
    /// manager.
    Open(PathBuf),
    /// Asks the user which app to open a file in.
    OpenWith(PathBuf),
    /// Opens the folder a file is in, with the file selected.
    ShowInFolder(PathBuf),
    /// Opens a directory in the file manager.
    OpenDirectory(PathBuf),
}

/// The first [`HEAD`](concierge_core::Opening::HEAD) bytes of `file`, or
/// all of it when it is shorter: what Open looks at to tell a document from
/// a program. It reads at offsets, so the file is left as it was opened.
fn head(file: &std::fs::File) -> std::io::Result<Vec<u8>> {
    use std::os::unix::fs::FileExt as _;

    let mut head = vec![0; concierge_core::Opening::HEAD];
    let mut filled = 0;
    while let Some(rest) = head.get_mut(filled..).filter(|rest| !rest.is_empty()) {
        match file.read_at(rest, filled as u64) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    head.truncate(filled);
    Ok(head)
}
