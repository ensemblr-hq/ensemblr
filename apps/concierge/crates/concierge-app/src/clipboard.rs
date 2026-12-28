//! What the clipboard holds beyond text, for the composers' paste: the files
//! a file manager copied, a place to keep a pasted picture until its message
//! takes it (ADR 0035), and copying a picture to the clipboard as an image
//! for the menu on a Task's files.
//!
//! GPUI reads text and pictures off the clipboard but not copied files, and
//! writes only text, so the platform half does those: the compositor or the
//! X server on Linux, the general pasteboard on macOS. Every read and copy
//! runs off the UI thread.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use chrono::Local;
use gpui::{App, AppContext as _, Global, Image, Task};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod offer;
mod pictures;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

/// Reads the files on the clipboard: `None` when it holds none.
type ReadFiles = Arc<dyn Fn() -> Option<Vec<PathBuf>> + Send + Sync>;

/// The files that wait for their message, which pruning leaves alone.
type Held = Rc<dyn Fn(&App) -> Vec<PathBuf>>;

/// The app's clipboard: where pasted pictures wait, how the clipboard's
/// files are read, and which pictures drafts still hold.
struct Clipboard {
    pictures: Option<PathBuf>,
    read_files: ReadFiles,
    held: Held,
}

impl Global for Clipboard {}

/// Sets the clipboard up for the app, and clears the pictures pasted long
/// enough ago, which no draft holds yet; each paste clears them again,
/// except the ones `held` names. Without it, paste takes text only.
pub(crate) fn start(held: impl Fn(&App) -> Vec<PathBuf> + 'static, cx: &mut App) {
    let pictures = pictures::directory();
    if let Some(directory) = pictures.clone() {
        cx.background_spawn(async move { pictures::prune(&directory, SystemTime::now(), &[]) })
            .detach();
    } else {
        tracing::warn!("there's no cache directory; pasted pictures can't be kept");
    }
    cx.set_global(Clipboard {
        pictures,
        read_files: Arc::new(platform::read_copied_files),
        held: Rc::new(held),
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
        held: Rc::new(|_| Vec::new()),
    });
}

/// The files the clipboard holds, read off the UI thread. `None` when the
/// app has no clipboard set up.
pub(crate) fn copied_files(cx: &App) -> Option<Task<Option<Vec<PathBuf>>>> {
    let read_files = Arc::clone(&cx.try_global::<Clipboard>()?.read_files);
    Some(cx.background_spawn(async move { read_files() }))
}

/// Keeps a pasted `image` as a file for an Attachment, off the UI thread,
/// and returns where, or what to tell the user. The pictures pasted long
/// enough ago that no draft holds go then, so an app left running doesn't
/// keep them all (ADR 0035).
pub(crate) fn keep_picture(image: Image, cx: &App) -> Task<Result<PathBuf, String>> {
    let clipboard = cx.try_global::<Clipboard>();
    let directory = clipboard.and_then(|clipboard| clipboard.pictures.clone());
    // shortcut: a picture on its way in a message, out of its draft, can go
    // if it is older than a day and another paste lands before the daemon
    // copies it; track sends too if that is ever seen.
    let held = clipboard
        .map(|clipboard| (clipboard.held)(cx))
        .unwrap_or_default();
    cx.background_spawn(async move {
        let directory = directory.ok_or_else(|| platform::NOWHERE_FOR_PICTURES.to_string())?;
        let kept = pictures::keep(&directory, &image, Local::now()).map_err(|error| {
            tracing::warn!(%error, directory = %directory.display(), "couldn't keep a pasted picture");
            format!("Couldn't keep the pasted picture. Paste it again. ({error})")
        });
        pictures::prune(&directory, SystemTime::now(), &held);
        kept
    })
}

/// Clears the kept files that are old enough and wait for no message, off the
/// UI thread. A Share that macOS had the app open may have brought new ones
/// (ADR 0292), which an app left running would otherwise keep until a paste.
/// Call it once the picker has the Share, so what it holds stays.
pub(crate) fn clear_old(cx: &App) {
    let Some(clipboard) = cx.try_global::<Clipboard>() else {
        return;
    };
    let Some(directory) = clipboard.pictures.clone() else {
        return;
    };
    // shortcut: a file on its way from the picker to a draft can go if it is
    // older than a day and another Share lands in that moment; track those too
    // if that is ever seen.
    let held = (clipboard.held)(cx);
    cx.background_spawn(async move { pictures::prune(&directory, SystemTime::now(), &held) })
        .detach();
}

/// Puts the picture at `path` on the clipboard as an image, off the UI
/// thread, so it pastes into another app as one. Resolves to what to tell
/// the user when it couldn't.
pub(crate) fn copy_image(path: &Path, cx: &App) -> Task<Result<(), String>> {
    let path = path.to_path_buf();
    cx.background_spawn(async move { platform::copy_image(&path) })
}
