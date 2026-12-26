//! Opening on macOS, through `NSWorkspace`: a file in the app Launch
//! Services picks for it, a directory in Finder, a file selected in its
//! Finder window, and a file in the app the user picks for Open with….
//!
//! Open looks at the file before anything opens it. It never opens a pipe,
//! a socket or a device, only shows it in its folder. A plain file is
//! opened read-only, without following a link and refusing whatever took
//! its place since it was looked up, and [`Opening`] judges it: its
//! executable bit, how it begins, and its name and the name of the file a
//! link leads to. A runnable one is shown in Finder instead, since Terminal
//! runs a `.command` and Script Editor a script. Launch Services gets the
//! file by its path, so the app may open it again there. A package, which
//! macOS opens as what it is (an `.app` launches), is shown in Finder too,
//! never opened.
//!
//! macOS has no dialog of its own for choosing an app, so Open with… asks
//! in an open panel, the way Finder's Open With ▸ Other… does, and opens
//! the file in the app picked there. The work runs on blocking threads off
//! the tokio runtime's workers; nothing here belongs to a window.

use ensemblr_lang::Msg;
use std::fs::{self, File};
use std::future::Future;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use concierge_core::Opening;
use gpui::{App, PathPromptOptions, Window};
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSError, NSString, NSURL};
use rustix::fs::{Mode, OFlags};

use super::Action;
use crate::words::msg;

/// How long a file gets to be looked at before Open says it isn't
/// answering: one on a stalled mount keeps the look waiting.
const LOOK_PATIENCE: Duration = Duration::from_secs(5);

/// How long the app picked for Open with… gets to say it opened the file.
const APP_PATIENCE: Duration = Duration::from_secs(20);

/// What the open panel's button says when Open with… asks for the app.
const CHOOSE_APP: Msg = msg("app-open");

/// What a directory must be named to be an app.
const APP_EXTENSION: &str = "app";

/// Why the system couldn't do it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum DesktopError {
    #[error("{} is no longer on disk", .0.display())]
    Missing(PathBuf),
    #[error("{} can't be read: {error}", .path.display())]
    Unreadable {
        path: PathBuf,
        error: std::io::Error,
    },
    /// The file didn't answer within [`LOOK_PATIENCE`], as one on a stalled
    /// mount doesn't.
    #[error("{} isn't answering", .0.display())]
    NotAnswering(PathBuf),
    /// Launch Services has no app for it, or wouldn't open it.
    #[error("macOS has no app for it, or wouldn't open it")]
    Declined,
    /// What Open with… was given isn't an app.
    #[error("{} isn't an app", .0.display())]
    NotAnApp(PathBuf),
    /// The open panel that asks for the app didn't open.
    #[error("the panel to choose an app didn't open")]
    NoChooser,
    /// The app picked for Open with… said it couldn't open the file, or
    /// didn't answer within [`APP_PATIENCE`].
    #[error("{} didn't open it", .0.display())]
    AppDeclined(PathBuf),
}

/// No window: nothing macOS shows here belongs to one.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Parent {}

impl Parent {
    /// Always `None`.
    pub(crate) const fn of(_window: &Window) -> Option<Self> {
        None
    }
}

/// An action, ready for [`perform`]: Open with… with the app the user
/// picked.
pub(crate) struct Prepared {
    action: Action,
    app: Option<PathBuf>,
}

/// Asks which app, for Open with…; any other action is ready as it is.
/// Resolves to `None` when the user cancelled the panel.
pub(crate) fn prepare(
    action: Action,
    _parent: Option<Parent>,
    cx: &App,
) -> impl Future<Output = Option<Result<Prepared, DesktopError>>> + use<> {
    let chooser = matches!(action, Action::OpenWith(_)).then(|| {
        cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(CHOOSE_APP.into()),
        })
    });
    async move {
        let Some(chooser) = chooser else {
            return Some(Ok(Prepared { action, app: None }));
        };
        match chooser.await {
            Ok(Ok(Some(paths))) => {
                let app = paths.into_iter().next()?;
                Some(Ok(Prepared {
                    action,
                    app: Some(app),
                }))
            }
            // Cancelled, or GPUI dropped the request, as when quitting.
            Ok(Ok(None)) | Err(_) => None,
            Ok(Err(error)) => {
                tracing::warn!(
                    error = format!("{error:#}"),
                    "couldn't open the app chooser"
                );
                Some(Err(DesktopError::NoChooser))
            }
        }
    }
}

/// Does the prepared action. Call it on the tokio runtime.
pub(crate) async fn perform(prepared: Prepared) -> Result<(), DesktopError> {
    let Prepared { action, app } = prepared;
    match action {
        Action::Open(path) => {
            let looked = look_at(&path).await?;
            blocking(move || open(&path, &looked)).await
        }
        Action::OpenWith(path) => {
            let app = app.ok_or(DesktopError::NoChooser)?;
            let looked = look_at(&path).await?;
            blocking(move || open_with(&path, &looked, &app)).await
        }
        Action::ShowInFolder(path) => {
            let real = real_path(&path).await?;
            blocking(move || {
                reveal(&real);
                Ok(())
            })
            .await
        }
        Action::OpenDirectory(path) => {
            let looked = look_at(&path).await?;
            if looked.kind != Kind::Directory {
                return Err(DesktopError::Missing(path));
            }
            blocking(move || open_directory(&looked.real)).await
        }
    }
}

/// A file looked at, and what it is.
struct Looked {
    /// Where it really is, links resolved.
    real: PathBuf,
    kind: Kind,
}

/// What a looked-at file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Directory,
    /// A plain file, and what Open does with it.
    File(Opening),
    /// A pipe, a socket or a device: nothing Open hands an app.
    Other,
}

/// Opens `path`, which `looked` says what it is, unless the app may run it.
fn open(path: &Path, looked: &Looked) -> Result<(), DesktopError> {
    match looked.kind {
        Kind::Directory => open_directory(&looked.real),
        Kind::File(Opening::DefaultApp) => open_url(&looked.real, false),
        Kind::File(Opening::ShowInFolder) | Kind::Other => {
            tracing::info!(path = %path.display(), "Open shows a runnable file in Finder");
            reveal(&looked.real);
            Ok(())
        }
    }
}

/// Opens the directory `real` in Finder, or shows it there when it is a
/// package, which would open as what it is.
fn open_directory(real: &Path) -> Result<(), DesktopError> {
    let workspace = NSWorkspace::sharedWorkspace();
    let runs = Opening::for_file(real, false, b"") == Opening::ShowInFolder;
    if runs || workspace.isFilePackageAtPath(&ns_string(real)) {
        tracing::info!(path = %real.display(), "Open shows a package in Finder");
        reveal(real);
        return Ok(());
    }
    open_url(real, true)
}

/// Hands `real` to Launch Services, which opens it in its default app.
fn open_url(real: &Path, directory: bool) -> Result<(), DesktopError> {
    if NSWorkspace::sharedWorkspace().openURL(&file_url(real, directory)) {
        Ok(())
    } else {
        Err(DesktopError::Declined)
    }
}

/// Opens `path` in `app`, or shows it in Finder when it is a pipe, a socket
/// or a device. The user picked the app, so a runnable file opens too.
fn open_with(path: &Path, looked: &Looked, app: &Path) -> Result<(), DesktopError> {
    if looked.kind == Kind::Other {
        tracing::info!(path = %path.display(), "Open with shows a pipe, socket or device in Finder");
        reveal(&looked.real);
        return Ok(());
    }
    let is_app = app
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(APP_EXTENSION))
        && app.is_dir();
    if !is_app {
        return Err(DesktopError::NotAnApp(app.to_path_buf()));
    }
    let (sender, answer) = mpsc::channel();
    // The block may be called on any thread, once; the sender goes with
    // the first call.
    let sender = Mutex::new(Some(sender));
    let done = RcBlock::new(
        move |_app: *mut NSRunningApplication, error: *mut NSError| {
            let sender = sender.lock().ok().and_then(|mut sender| sender.take());
            if let Some(sender) = sender {
                let _gone = sender.send(error.is_null());
            }
        },
    );
    let files =
        NSArray::from_retained_slice(&[file_url(&looked.real, looked.kind == Kind::Directory)]);
    NSWorkspace::sharedWorkspace().openURLs_withApplicationAtURL_configuration_completionHandler(
        &files,
        &file_url(app, true),
        &NSWorkspaceOpenConfiguration::configuration(),
        Some(&*done),
    );
    match answer.recv_timeout(APP_PATIENCE) {
        Ok(true) => Ok(()),
        Ok(false) | Err(_) => Err(DesktopError::AppDeclined(app.to_path_buf())),
    }
}

/// Opens the Finder window of the folder `real` is in, with `real`
/// selected. It never opens `real` itself.
fn reveal(real: &Path) {
    let selected = NSArray::from_retained_slice(&[file_url(real, real.is_dir())]);
    NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&selected);
}

/// `path` as a file URL.
fn file_url(path: &Path, directory: bool) -> objc2::rc::Retained<NSURL> {
    NSURL::fileURLWithPath_isDirectory(&ns_string(path), directory)
}

/// `path` as an `NSString`. macOS paths are UTF-8; one that isn't is
/// written with replacement characters, and names no file.
fn ns_string(path: &Path) -> objc2::rc::Retained<NSString> {
    NSString::from_str(&String::from_utf8_lossy(path.as_os_str().as_bytes()))
}

/// Runs `work` on a blocking thread, where the system's calls may wait.
async fn blocking(
    work: impl FnOnce() -> Result<(), DesktopError> + Send + 'static,
) -> Result<(), DesktopError> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, "opening on the desktop failed");
            Err(DesktopError::Declined)
        })
}

/// [`look_once`] off the runtime's workers, as [`off_the_runtime`] runs it.
///
/// # Errors
///
/// Why `path` can't be looked at, or that it didn't answer in time.
async fn look_at(path: &Path) -> Result<Looked, DesktopError> {
    off_the_runtime(path, look_once).await
}

/// Runs `look` on `path` on a thread of its own, giving up on it after
/// [`LOOK_PATIENCE`]. The thread is left to finish whenever the mount
/// answers.
///
/// # Errors
///
/// What `look` failed with, or that it didn't answer in time.
async fn off_the_runtime<T: Send + 'static>(
    path: &Path,
    look: impl FnOnce(&Path) -> Result<T, DesktopError> + Send + 'static,
) -> Result<T, DesktopError> {
    let owned = path.to_path_buf();
    match tokio::time::timeout(
        LOOK_PATIENCE,
        tokio::task::spawn_blocking(move || look(&owned)),
    )
    .await
    {
        Ok(Ok(looked)) => looked,
        Ok(Err(error)) => Err(unreadable(path, std::io::Error::other(error))),
        Err(_late) => Err(DesktopError::NotAnswering(path.to_path_buf())),
    }
}

/// Where `path` really is, links resolved, as [`look_at`] finds it but
/// without reading anything: what Show in folder needs.
///
/// # Errors
///
/// Why `path` can't be resolved, or that it didn't answer in time.
async fn real_path(path: &Path) -> Result<PathBuf, DesktopError> {
    off_the_runtime(path, |owned| {
        fs::canonicalize(owned).map_err(|error| unreadable(owned, error))
    })
    .await
}

/// Looks at what `path` is: its type, and for a plain file its executable
/// bit, how it begins, and its name and the one a link leads to, since a
/// link named like a document may lead to a launcher. What isn't a plain
/// file is never opened.
fn look_once(path: &Path) -> Result<Looked, DesktopError> {
    let fail = |error: std::io::Error| unreadable(path, error);
    let real = fs::canonicalize(path).map_err(fail)?;
    let metadata = fs::metadata(&real).map_err(fail)?;
    let kind = if metadata.is_dir() {
        Kind::Directory
    } else if metadata.is_file() {
        let file = open_unchanged(&real, &metadata).map_err(fail)?;
        let executable = metadata.mode() & 0o111 != 0;
        let head = super::head(&file).map_err(fail)?;
        let runs = [path, real.as_path()]
            .into_iter()
            .any(|name| Opening::for_file(name, executable, &head) == Opening::ShowInFolder);
        Kind::File(if runs {
            Opening::ShowInFolder
        } else {
            Opening::DefaultApp
        })
    } else {
        Kind::Other
    };
    Ok(Looked { real, kind })
}

/// Opens the plain file at `real` read-only, without following a link or
/// waiting, and refuses whatever took its place there since `metadata`.
fn open_unchanged(real: &Path, metadata: &fs::Metadata) -> std::io::Result<File> {
    let flags =
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::NOCTTY | OFlags::CLOEXEC;
    let file = File::from(rustix::fs::open(real, flags, Mode::empty())?);
    let now = file.metadata()?;
    if (now.dev(), now.ino()) != (metadata.dev(), metadata.ino()) || !now.is_file() {
        return Err(std::io::Error::other(
            "it was replaced while it was being opened",
        ));
    }
    Ok(file)
}

fn unreadable(path: &Path, error: std::io::Error) -> DesktopError {
    if error.kind() == ErrorKind::NotFound {
        DesktopError::Missing(path.to_path_buf())
    } else {
        DesktopError::Unreadable {
            path: path.to_path_buf(),
            error,
        }
    }
}
