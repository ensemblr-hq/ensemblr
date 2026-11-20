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

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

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

/// Opens the file at `path` to read, refusing anything but a plain file: a
/// pipe or a device a Task left there would hold the reader up for good.
pub(crate) fn open_plain_file(path: &Path) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags};

    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC;
    let file = File::from(rustix::fs::open(path, flags, Mode::empty())?);
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "it isn't a plain file",
        ))
    }
}

/// The first [`HEAD`](concierge_core::Opening::HEAD) bytes of `file`, or
/// all of it when it is shorter: what Open looks at to tell a document from
/// a program. It reads at offsets, so the file is left as it was opened.
fn head(file: &File) -> io::Result<Vec<u8>> {
    use std::os::unix::fs::FileExt as _;

    let mut head = vec![0; concierge_core::Opening::HEAD];
    let mut filled = 0;
    while let Some(rest) = head.get_mut(filled..).filter(|rest| !rest.is_empty()) {
        match file.read_at(rest, filled as u64) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    head.truncate(filled);
    Ok(head)
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::open_plain_file;

    #[test]
    fn a_plain_file_opens_and_a_pipe_in_its_place_is_refused_without_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().join("SKILL.md");
        std::fs::write(&plain, "text").unwrap();
        let pipe = dir.path().join("picture.png");
        assert!(
            Command::new("mkfifo")
                .arg(&pipe)
                .status()
                .unwrap()
                .success()
        );

        assert!(open_plain_file(&plain).is_ok());
        let refused = open_plain_file(&pipe).unwrap_err();
        assert_eq!(refused.kind(), std::io::ErrorKind::InvalidInput);
    }
}
