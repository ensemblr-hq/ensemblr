//! What the desktop's clipboard holds beyond text, for the composers' Ctrl+V:
//! the files a file manager copied, and a place to keep a pasted picture
//! until its message takes it (ADR 0035).
//!
//! GPUI reads text and pictures off the clipboard, never the
//! `text/uri-list` a file manager puts there, so the files are read here:
//! through the compositor's data-control protocol on Wayland, and through the
//! X server where the compositor has none (GNOME's, through Xwayland) or
//! there is no Wayland. Each read opens a connection of its own, runs off the
//! UI thread and gives up after [`READ_TIMEOUT`]; GPUI's connection is never
//! touched.

use std::fs::File;
use std::io::{self, Read as _};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Local;
use gpui::{App, AppContext as _, Global, Image, Task};
use rustix::event::{PollFd, PollFlags, Timespec};

mod copy;
mod pictures;
mod wayland;
mod x11;

/// How long a read of the clipboard's files waits for the app that owns it.
const READ_TIMEOUT: Duration = Duration::from_secs(2);

/// The longest file list read; a list of every file in a big folder isn't
/// worth attaching, and the daemon takes 20 files a message anyway.
const MAX_LIST_BYTES: usize = 1 << 20;

/// The clipboard types that list copied files, the one file managers agree
/// on first. GNOME's own starts with a line saying "copy" or "cut".
const FILE_LIST_TYPES: [&str; 2] = ["text/uri-list", "x-special/gnome-copied-files"];

/// What the user hears when a pasted picture can't be kept.
const NOWHERE_FOR_PICTURES: &str =
    "Neither XDG_CACHE_HOME nor HOME is set, so there's nowhere to keep a pasted picture.";

/// Reads the files on the clipboard: `None` when it holds none.
type ReadFiles = Arc<dyn Fn() -> Option<Vec<PathBuf>> + Send + Sync>;

/// The app's clipboard: where pasted pictures wait, and how the clipboard's
/// files are read.
struct Clipboard {
    pictures: Option<PathBuf>,
    read_files: ReadFiles,
}

impl Global for Clipboard {}

/// Sets the clipboard up for the app. Without it, Ctrl+V pastes text only.
pub(crate) fn start(cx: &mut App) {
    let pictures = pictures::directory();
    if pictures.is_none() {
        tracing::warn!("neither XDG_CACHE_HOME nor HOME is set; pasted pictures can't be kept");
    }
    cx.set_global(Clipboard {
        pictures,
        read_files: Arc::new(read_copied_files),
    });
}

/// Sets the clipboard up with pictures kept in `pictures` and its files
/// read by `read_files`, for the tests.
#[cfg(test)]
pub(crate) fn install(
    pictures: &Path,
    read_files: impl Fn() -> Option<Vec<PathBuf>> + Send + Sync + 'static,
    cx: &mut App,
) {
    cx.set_global(Clipboard {
        pictures: Some(pictures.to_path_buf()),
        read_files: Arc::new(read_files),
    });
}

/// The files the clipboard holds, read off the UI thread. `None` when the
/// app has no clipboard set up.
pub(crate) fn copied_files(cx: &App) -> Option<Task<Option<Vec<PathBuf>>>> {
    let read_files = Arc::clone(&cx.try_global::<Clipboard>()?.read_files);
    Some(cx.background_spawn(async move { read_files() }))
}

/// Keeps a pasted `image` as a file for an Attachment, off the UI thread,
/// and returns where, or what to tell the user.
pub(crate) fn keep_picture(image: Image, cx: &App) -> Task<Result<PathBuf, String>> {
    let directory = cx
        .try_global::<Clipboard>()
        .and_then(|clipboard| clipboard.pictures.clone());
    cx.background_spawn(async move {
        let directory = directory.ok_or_else(|| NOWHERE_FOR_PICTURES.to_owned())?;
        pictures::keep(&directory, &image, Local::now()).map_err(|error| {
            tracing::warn!(%error, directory = %directory.display(), "couldn't keep a pasted picture");
            format!("Couldn't keep the pasted picture: {error}")
        })
    })
}

/// Puts the picture at `path` on the desktop's clipboard as an image, off
/// the UI thread, so it pastes into another app as one. Resolves to what to
/// tell the user when it couldn't.
pub(crate) fn copy_image(path: &Path, cx: &App) -> Task<Result<(), String>> {
    let path = path.to_path_buf();
    cx.background_spawn(async move { copy::image(&path) })
}

/// Why the clipboard's files couldn't be read.
#[derive(Debug, thiserror::Error)]
enum ReadError {
    /// No Wayland compositor to ask.
    #[error("no Wayland compositor: {0}")]
    NoWayland(String),
    /// The compositor offers neither data-control protocol.
    #[error("the compositor offers no data-control protocol")]
    NoDataControl,
    /// No X server to ask.
    #[error("no X server: {0}")]
    NoX11(String),
    #[error("the Wayland connection failed: {0}")]
    Wayland(String),
    #[error("the X11 connection failed: {0}")]
    X11(String),
    #[error("the app that owns the clipboard didn't answer in time")]
    TimedOut,
    #[error("the clipboard's file list is too long")]
    TooLong,
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl ReadError {
    /// Whether this only says there is nothing of the kind to ask, rather
    /// than that asking went wrong.
    const fn is_absent(&self) -> bool {
        matches!(
            self,
            Self::NoWayland(_) | Self::NoDataControl | Self::NoX11(_)
        )
    }
}

/// Reads the files on the clipboard from the compositor, or from the X
/// server when the compositor can't say. Blocks for up to
/// [`READ_TIMEOUT`] per display.
fn read_copied_files() -> Option<Vec<PathBuf>> {
    let list = match wayland::file_list(Instant::now() + READ_TIMEOUT) {
        Err(error) if error.is_absent() => {
            tracing::debug!(%error, "reading the clipboard's files from X11 instead");
            x11::file_list(Instant::now() + READ_TIMEOUT)
        }
        read => read,
    };
    match list {
        Ok(list) => list
            .map(|list| file_paths(&list))
            .filter(|paths| !paths.is_empty()),
        Err(error) if error.is_absent() => {
            tracing::debug!(%error, "no clipboard to read files from");
            None
        }
        Err(error) => {
            tracing::warn!(%error, "couldn't read the files on the clipboard");
            None
        }
    }
}

/// The local files a `text/uri-list` or `x-special/gnome-copied-files`
/// names, in order. Comments, the "copy" or "cut" line and URIs that aren't
/// local files are left out.
fn file_paths(list: &[u8]) -> Vec<PathBuf> {
    list.split(|&byte| byte == b'\n')
        .map(<[u8]>::trim_ascii)
        .filter_map(file_path)
        .collect()
}

/// The path a `file:` URI names on this machine: no host, or `localhost`.
fn file_path(uri: &[u8]) -> Option<PathBuf> {
    let rest = uri.strip_prefix(b"file:")?;
    let path = match rest.strip_prefix(b"//") {
        Some(authority) => {
            let slash = authority.iter().position(|&byte| byte == b'/')?;
            let (host, path) = authority.split_at(slash);
            if !host.is_empty() && !host.eq_ignore_ascii_case(b"localhost") {
                return None;
            }
            path
        }
        None => rest,
    };
    if !path.starts_with(b"/") {
        return None;
    }
    let decoded: Vec<u8> = percent_encoding::percent_decode(path).collect();
    Some(PathBuf::from(std::ffi::OsString::from_vec(decoded)))
}

/// Waits until `fd` has something to read, or `deadline` passes.
fn wait_readable(fd: impl AsFd, deadline: Instant) -> Result<(), ReadError> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(ReadError::TimedOut);
    }
    let timeout = Timespec::try_from(left).map_err(|_| ReadError::TimedOut)?;
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    match rustix::event::poll(&mut fds, Some(&timeout)) {
        Ok(0) => Err(ReadError::TimedOut),
        Ok(_) | Err(rustix::io::Errno::INTR) => Ok(()),
        Err(error) => Err(io::Error::from(error).into()),
    }
}

/// Reads what the clipboard's owner writes into `pipe` until it closes it,
/// giving up at `deadline` or past [`MAX_LIST_BYTES`].
fn read_pipe(pipe: OwnedFd, deadline: Instant) -> Result<Vec<u8>, ReadError> {
    let mut pipe = File::from(pipe);
    let mut list = Vec::new();
    let mut chunk = [0_u8; 8192];
    loop {
        wait_readable(&pipe, deadline)?;
        match pipe.read(&mut chunk) {
            Ok(0) => return Ok(list),
            Ok(read) => {
                list.extend_from_slice(chunk.get(..read).unwrap_or_default());
                if list.len() > MAX_LIST_BYTES {
                    return Err(ReadError::TooLong);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    #[test]
    fn a_uri_list_names_its_local_files_in_order() {
        let list = b"# copied by Dolphin\r\n\
            file:///home/me/report.pdf\r\n\
            file:///home/me/My%20Notes.md\r\n";

        assert_eq!(
            file_paths(list),
            [
                PathBuf::from("/home/me/report.pdf"),
                PathBuf::from("/home/me/My Notes.md"),
            ]
        );
    }

    #[test]
    fn gnomes_list_skips_its_copy_line() {
        let list = b"copy\nfile:///home/me/a.png\nfile:///home/me/b.png";

        assert_eq!(
            file_paths(list),
            [
                PathBuf::from("/home/me/a.png"),
                PathBuf::from("/home/me/b.png")
            ]
        );
    }

    #[test]
    fn only_files_on_this_machine_are_listed() {
        let list = b"sftp://server/home/me/a.txt\n\
            file://server/home/me/b.txt\n\
            file://localhost/home/me/c.txt\n\
            file:/home/me/d.txt\n\
            file:relative.txt\n\
            https://example.com/e.txt";

        assert_eq!(
            file_paths(list),
            [
                PathBuf::from("/home/me/c.txt"),
                PathBuf::from("/home/me/d.txt")
            ]
        );
    }

    #[test]
    fn a_name_that_isnt_utf8_survives_decoding() {
        let paths = file_paths(b"file:///home/me/caf%E9.txt");

        assert_eq!(
            paths,
            [PathBuf::from(std::ffi::OsString::from_vec(
                b"/home/me/caf\xe9.txt".to_vec()
            ))]
        );
    }

    #[test]
    fn a_pipe_is_read_until_its_writer_closes_it() {
        let (reader, mut writer) = io::pipe().unwrap();
        writer.write_all(b"file:///home/me/a.txt\n").unwrap();
        drop(writer);

        let list = read_pipe(reader.into(), Instant::now() + Duration::from_secs(5)).unwrap();

        assert_eq!(list, b"file:///home/me/a.txt\n");
    }

    /// The desktop's own clipboard, read the way Ctrl+V reads it, from the
    /// compositor and from the X server. `just test-live-clipboard` runs it;
    /// copy some files in a file manager first.
    #[test]
    fn the_desktops_clipboard_lists_the_copied_files() {
        if std::env::var_os("CONCIERGE_LIVE_CLIPBOARD").is_none() {
            return;
        }
        let deadline = || Instant::now() + READ_TIMEOUT;
        for (source, read) in [
            ("Wayland data control", wayland::file_list(deadline())),
            ("X11", x11::file_list(deadline())),
        ] {
            match read {
                Ok(Some(list)) => {
                    let paths = file_paths(&list);
                    println!("{source}: {} file(s)", paths.len());
                    for path in paths {
                        println!("  - {}", path.display());
                    }
                }
                Ok(None) => println!("{source}: no files on the clipboard"),
                Err(error) => println!("{source}: {error}"),
            }
        }
    }

    #[test]
    fn an_owner_that_never_writes_is_given_up_on() {
        let (reader, writer) = io::pipe().unwrap();

        let read = read_pipe(reader.into(), Instant::now() + Duration::from_millis(20));

        assert!(matches!(read, Err(ReadError::TimedOut)));
        drop(writer);
    }
}
