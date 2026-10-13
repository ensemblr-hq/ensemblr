//! Opening on Linux: the files a Task shows, and its directories, in the
//! desktop's own apps, through `xdg-open` and the XDG `OpenURI` portal, and
//! the file manager's `org.freedesktop.FileManager1` to show a file
//! selected in its folder.
//!
//! Claude made most of these files, so Open never hands the desktop one it
//! may run. It takes hold of the file once without opening it for reading
//! (`O_PATH`), so a pipe, a socket or a device is never opened and is only
//! shown in its folder. A plain file is opened again, read-only, through
//! that hold, and [`Opening`] judges the open file: its executable bit, how
//! it begins, and its name and the name of the file a link leads to. A
//! runnable one is shown in its folder instead; any other goes to
//! `xdg-open` by where it really is, which opens it in the app the desktop
//! has for its type, as its file manager would. Unlike the portal, which is
//! handed the open file that was judged, the opener finds the file by that
//! path again, as the app it starts does either way. The portal can't open
//! a file in its default app: for a local file it shows its app chooser
//! every time until the user makes one app the default there, whatever the
//! app asks (xdg-desktop-portal's `open-uri.c`). So it opens a file only
//! where no opener is installed.
//! Open with… still goes to the portal's app chooser, where the user picks
//! the app. Showing a file in its folder never runs it, so it only takes hold
//! of it and reads nothing: a file nobody may read is shown all the same.
//!
//! [`perform`] runs on the tokio runtime, on a session bus connection of its
//! own, as the tray's and the global shortcut's do (ADR 0020).

use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::fd::{AsRawFd as _, OwnedFd};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use ashpd::desktop::ResponseError;
use ashpd::desktop::open_uri::{OpenDirectoryRequest, OpenFileRequest};
use ashpd::{PortalError, WindowIdentifier};
use concierge_core::Opening;
use gpui::{App, Window};
use percent_encoding::{AsciiSet, CONTROLS, percent_encode};
use raw_window_handle::{
    HasDisplayHandle as _, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use rustix::fs::{FileType, Mode, OFlags, Stat};
use zbus::Connection;

use super::Action;

/// The file manager's interface, which Dolphin, Nautilus, Nemo, Thunar and
/// most others implement.
const FILE_MANAGER: &str = "org.freedesktop.FileManager1";
const FILE_MANAGER_PATH: &str = "/org/freedesktop/FileManager1";

/// How long the file manager gets to answer, starting first if it isn't
/// running.
const FILE_MANAGER_PATIENCE: Duration = Duration::from_secs(20);

/// How long a file gets to be looked at, or held, before the desktop says it
/// isn't answering: one on a stalled mount keeps the look waiting, and
/// nothing else would tell the user why nothing opened.
const LOOK_PATIENCE: Duration = Duration::from_secs(5);

/// What opens a file in the app the desktop has for its type, given the
/// file's path last: `xdg-open`, which hands it to the desktop's own opener
/// (`kde-open`, `gio open`), as GPUI's `open_with_system` does.
const XDG_OPEN: &[&str] = &["xdg-open"];

/// How long the opener gets to say whether it opened the file. On a desktop
/// it has no opener for, `xdg-open` starts the app itself and waits for it
/// to quit, so one still running by then has started it.
const XDG_OPEN_PATIENCE: Duration = Duration::from_secs(10);

/// `xdg-open`'s exit status for a file that isn't there.
const XDG_OPEN_NO_FILE: i32 = 2;

/// `xdg-open`'s exit status when the tool it needs on this desktop isn't
/// installed.
const XDG_OPEN_NO_TOOL: i32 = 3;

/// The bus's errors for a call nobody answers: no such service, or one
/// without the portal's interface or method.
const NOT_THERE: [&str; 5] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.UnknownMethod",
    "org.freedesktop.DBus.Error.UnknownInterface",
    "org.freedesktop.DBus.Error.UnknownObject",
];

/// What a `file://` URI leaves out of a path: what URIs reserve, and
/// anything that isn't printable ASCII.
const URI_ESCAPED: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

/// Why the desktop couldn't do it.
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
    #[error("the session bus can't be reached ({0})")]
    Bus(#[from] zbus::Error),
    #[error(
        "no desktop portal opens files ({0}). Install an XDG desktop portal, such as \
         xdg-desktop-portal-gtk or xdg-desktop-portal-kde"
    )]
    NoPortal(ashpd::Error),
    /// The portal answered no: no app opens the file, or it wouldn't for
    /// another reason it doesn't say.
    #[error("the desktop said no, or has no app for it")]
    Declined,
    #[error("the desktop refused ({0})")]
    Refused(ashpd::Error),
}

/// The window a portal dialog belongs to, by its raw handles. They are
/// turned into the portal's name for it only when a dialog needs it.
#[derive(Clone, Copy)]
pub(crate) struct Parent {
    window: RawWindowHandle,
    display: RawDisplayHandle,
}

impl Parent {
    /// `window`'s handles, where GPUI has them.
    pub(crate) fn of(window: &Window) -> Option<Self> {
        Some(Self {
            // GPUI's own `window_handle` names the window, not its surface.
            window: HasWindowHandle::window_handle(window).ok()?.as_raw(),
            display: window.display_handle().ok()?.as_raw(),
        })
    }

    /// The portal's name for the window: its X11 id, or on Wayland a handle
    /// exported through xdg-foreign, which lasts as long as the identifier.
    async fn identify(self) -> Option<WindowIdentifier> {
        WindowIdentifier::from_raw_handle(&self.window, Some(&self.display)).await
    }
}

/// An action, ready for [`perform`]: with the portal's name for the window
/// its dialogs belong to.
pub(crate) struct Prepared {
    action: Action,
    parent: Option<WindowIdentifier>,
}

/// Names `parent` for the portal, on the UI's executor. Always ready: Linux
/// asks the user nothing before the portal does. Resolves to `None` only
/// where the user cancelled, which Linux never does here.
pub(crate) fn prepare(
    action: Action,
    parent: Option<Parent>,
    _cx: &App,
) -> impl Future<Output = Option<Result<Prepared, DesktopError>>> + use<> {
    async move {
        let parent = match parent {
            Some(parent) => parent.identify().await,
            None => None,
        };
        Some(Ok(Prepared { action, parent }))
    }
}

/// Does the prepared action, with the desktop's dialogs, such as the app
/// chooser, belonging to its window. Call it on the tokio runtime.
pub(crate) async fn perform(prepared: Prepared) -> Result<(), DesktopError> {
    let Prepared { action, parent } = prepared;
    let connection = Connection::session().await?;
    perform_on(&connection, XDG_OPEN, action, parent).await
}

/// Does `action` on `connection`'s bus, opening a file in its default app
/// with `xdg_open`.
async fn perform_on(
    connection: &Connection,
    xdg_open: &[&str],
    action: Action,
    parent: Option<WindowIdentifier>,
) -> Result<(), DesktopError> {
    match action {
        Action::Open(path) => open(connection, xdg_open, &path, parent).await,
        Action::OpenWith(path) => {
            let opened = look_at(&path).await?;
            if opened.kind == Kind::Other {
                tracing::info!(path = %path.display(), "Open with shows a pipe, socket or device in its folder");
                return show_in_folder(connection, &opened.real, &opened, parent).await;
            }
            open_file(connection, &opened.file, parent, true).await
        }
        Action::ShowInFolder(path) => {
            let opened = hold(&path).await?;
            show_in_folder(connection, &path, &opened, parent).await
        }
        Action::OpenDirectory(path) => {
            let opened = hold(&path).await?;
            if opened.kind != Kind::Directory {
                return Err(DesktopError::Missing(path));
            }
            open_directory(connection, &opened, parent).await
        }
    }
}

/// Opens `path` in its default app, unless that app may run it.
async fn open(
    connection: &Connection,
    xdg_open: &[&str],
    path: &Path,
    parent: Option<WindowIdentifier>,
) -> Result<(), DesktopError> {
    let opened = look_at(path).await?;
    match opened.kind {
        Kind::Directory => open_directory(connection, &opened, parent).await,
        Kind::File(Opening::DefaultApp) => {
            open_in_default_app(connection, xdg_open, &opened, parent).await
        }
        Kind::File(Opening::ShowInFolder) | Kind::Other => {
            tracing::info!(path = %path.display(), "Open shows a runnable file in its folder");
            show_in_folder(connection, &opened.real, &opened, parent).await
        }
    }
}

/// A file opened once to be looked at, and what it is. Whatever happens to
/// it after goes through this one open file, never its path again, so a
/// Task can't swap the file between the look and what follows.
struct Opened {
    /// Open read-only when it is a directory, or a plain file [`open_once`]
    /// looked at; otherwise only held (`O_PATH`), never opened for reading.
    file: File,
    /// Where it really is, links resolved: what the open file is.
    real: PathBuf,
    kind: Kind,
}

/// What an opened file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Directory,
    /// A plain file, and what Open does with it.
    File(Opening),
    /// A pipe, a socket or a device: nothing Open hands an app.
    Other,
}

/// [`open_once`] off the runtime's threads, since a file on a stalled
/// mount can keep it waiting, and for no longer than [`LOOK_PATIENCE`].
async fn look_at(path: &Path) -> Result<Opened, DesktopError> {
    off_the_runtime(path, LOOK_PATIENCE, open_once).await
}

/// [`hold_once`], as [`look_at`] does it: what Show in folder and opening a
/// directory need, which never reads the file.
async fn hold(path: &Path) -> Result<Opened, DesktopError> {
    off_the_runtime(path, LOOK_PATIENCE, hold_once).await
}

/// Runs `look` on `path` on a thread of its own, giving up on it after
/// `patience`. The thread is left to finish whenever the mount answers, and
/// closes whatever it opened then.
async fn off_the_runtime(
    path: &Path,
    patience: Duration,
    look: impl FnOnce(&Path) -> Result<Opened, DesktopError> + Send + 'static,
) -> Result<Opened, DesktopError> {
    let owned = path.to_path_buf();
    match tokio::time::timeout(patience, tokio::task::spawn_blocking(move || look(&owned))).await {
        Ok(looked) => looked.map_err(|error| unreadable(path, std::io::Error::other(error)))?,
        Err(_late) => Err(DesktopError::NotAnswering(path.to_path_buf())),
    }
}

/// A path taken hold of, before anything is read from what it leads to.
struct Held {
    /// What it leads to, held with `O_PATH`.
    handle: OwnedFd,
    stat: Stat,
    /// Where `handle` is in `/proc`.
    by_fd: PathBuf,
    /// Where it really is, links resolved.
    real: PathBuf,
}

/// Takes hold of `path`, following a link, without opening what it leads to
/// for reading, so a device sees nothing and a pipe is never waited on, and
/// a file nobody may read is held all the same.
fn take_hold(path: &Path) -> Result<Held, DesktopError> {
    let fail = |error: std::io::Error| unreadable(path, error);
    let handle = rustix::fs::open(path, OFlags::PATH | OFlags::CLOEXEC, Mode::empty())
        .map_err(|errno| fail(errno.into()))?;
    let stat = rustix::fs::fstat(&handle).map_err(|errno| fail(errno.into()))?;
    let by_fd = PathBuf::from(format!("/proc/self/fd/{}", handle.as_raw_fd()));
    let real = match fs::read_link(&by_fd) {
        Ok(real) => real,
        Err(error) => {
            tracing::warn!(%error, "can't tell where an open file is; judging it by where its path leads");
            fs::canonicalize(path).map_err(fail)?
        }
    };
    Ok(Held {
        handle,
        stat,
        by_fd,
        real,
    })
}

/// What `path` is, as far as its type tells: held, and for a directory
/// opened again, but never read. What Open hands an app is not judged, so
/// this is for what only shows the file or its folder.
fn hold_once(path: &Path) -> Result<Opened, DesktopError> {
    let Held {
        handle,
        stat,
        by_fd,
        real,
    } = take_hold(path)?;
    let (file, kind) = match FileType::from_raw_mode(stat.st_mode) {
        FileType::Directory => {
            let file = reopen(&by_fd, &real, &stat, OFlags::DIRECTORY).unwrap_or_else(|error| {
                tracing::info!(%error, "can't open a directory for reading; holding it instead");
                File::from(handle)
            });
            (file, Kind::Directory)
        }
        FileType::RegularFile => (File::from(handle), Kind::File(Opening::DefaultApp)),
        _ => (File::from(handle), Kind::Other),
    };
    Ok(Opened { file, real, kind })
}

/// Takes hold of `path` and looks at what it is: its type, and for a plain
/// file its executable bit, how it begins, and its name and the one the link
/// leads to, since a link named like a document may lead to a launcher. What
/// isn't a plain file or a directory is never opened, so a device sees
/// nothing and a pipe is never waited on.
fn open_once(path: &Path) -> Result<Opened, DesktopError> {
    let fail = |error: std::io::Error| unreadable(path, error);
    let Held {
        handle,
        stat,
        by_fd,
        real,
    } = take_hold(path)?;
    let (file, kind) = match FileType::from_raw_mode(stat.st_mode) {
        FileType::Directory => (
            reopen(&by_fd, &real, &stat, OFlags::DIRECTORY).map_err(fail)?,
            Kind::Directory,
        ),
        FileType::RegularFile => {
            let file = reopen(&by_fd, &real, &stat, OFlags::empty()).map_err(fail)?;
            let executable = stat.st_mode & 0o111 != 0;
            let head = super::head(&file).map_err(fail)?;
            let runs = [path, real.as_path()]
                .into_iter()
                .any(|name| Opening::for_file(name, executable, &head) == Opening::ShowInFolder);
            let opening = if runs {
                Opening::ShowInFolder
            } else {
                Opening::DefaultApp
            };
            (file, Kind::File(opening))
        }
        _ => (File::from(handle), Kind::Other),
    };
    Ok(Opened { file, real, kind })
}

/// Opens the file `by_fd` holds again, read-only: through `/proc`, or,
/// where that isn't there, at `real`, refusing whatever took its place
/// there since `stat`.
fn reopen(by_fd: &Path, real: &Path, stat: &Stat, flags: OFlags) -> std::io::Result<File> {
    let flags = flags | OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC;
    if let Ok(file) = rustix::fs::open(by_fd, flags, Mode::empty()) {
        return Ok(File::from(file));
    }
    let file = rustix::fs::open(real, flags | OFlags::NOFOLLOW, Mode::empty())?;
    let now = rustix::fs::fstat(&file)?;
    if (now.st_dev, now.st_ino) != (stat.st_dev, stat.st_ino) {
        return Err(std::io::Error::other(
            "it was replaced while it was being opened",
        ));
    }
    Ok(File::from(file))
}

/// Opens the plain file `opened` in the app the desktop has for its type,
/// through `xdg_open`, by where it really is, or through the portal where no
/// opener is installed.
async fn open_in_default_app(
    connection: &Connection,
    xdg_open: &[&str],
    opened: &Opened,
    parent: Option<WindowIdentifier>,
) -> Result<(), DesktopError> {
    match run_xdg_open(xdg_open, &opened.real, XDG_OPEN_PATIENCE).await? {
        Ran::Opened => Ok(()),
        Ran::NoOpener => open_file(connection, &opened.file, parent, false).await,
    }
}

/// What the opener made of a file it was given.
#[derive(Debug, PartialEq, Eq)]
enum Ran {
    Opened,
    /// Nothing here opens files: no `xdg-open`, or not the tool it needs on
    /// this desktop.
    NoOpener,
}

/// Runs `xdg_open` on `path`, and waits up to `patience` for its answer.
async fn run_xdg_open(
    xdg_open: &[&str],
    path: &Path,
    patience: Duration,
) -> Result<Ran, DesktopError> {
    let Some((program, args)) = xdg_open.split_first() else {
        return Ok(Ran::NoOpener);
    };
    let started = tokio::process::Command::new(program)
        .args(args)
        .arg(path)
        .stdin(Stdio::null())
        .spawn();
    let mut child = match started {
        Ok(child) => child,
        Err(error) => {
            tracing::info!(%error, program, "can't start the desktop's opener; asking the portal");
            return Ok(Ran::NoOpener);
        }
    };
    match tokio::time::timeout(patience, child.wait()).await {
        Ok(Ok(status)) => xdg_open_said(status, path),
        Ok(Err(error)) => {
            tracing::warn!(%error, program, "lost track of the desktop's opener; taking it that it opened the file");
            Ok(Ran::Opened)
        }
        // It started the app and waits for it; tokio reaps it when it quits.
        Err(_still_running) => Ok(Ran::Opened),
    }
}

/// What the opener's exit `status` says about opening `path`.
fn xdg_open_said(status: ExitStatus, path: &Path) -> Result<Ran, DesktopError> {
    match status.code() {
        Some(0) => Ok(Ran::Opened),
        Some(XDG_OPEN_NO_TOOL) => {
            tracing::info!("xdg-open has no tool for this desktop; asking the portal");
            Ok(Ran::NoOpener)
        }
        Some(XDG_OPEN_NO_FILE) => Err(DesktopError::Missing(path.to_path_buf())),
        _ => {
            tracing::warn!(%status, path = %path.display(), "the desktop's opener couldn't open a file");
            Err(DesktopError::Declined)
        }
    }
}

/// Hands `file` to the portal, which opens it in the app the desktop picks,
/// or first asks the user which when `ask`.
async fn open_file(
    connection: &Connection,
    file: &File,
    parent: Option<WindowIdentifier>,
    ask: bool,
) -> Result<(), DesktopError> {
    let answer = OpenFileRequest::default()
        .identifier(parent)
        .ask(ask)
        .writeable(false)
        .connection(Some(connection.clone()))
        .send_file(file)
        .await
        .and_then(|request| request.response());
    answered(answer)
}

/// Opens the folder `path` is in with `path` selected, through the file
/// manager, or through the portal, given `opened`, the file `path` names,
/// where no file manager answers. Neither runs the file.
async fn show_in_folder(
    connection: &Connection,
    path: &Path,
    opened: &Opened,
    parent: Option<WindowIdentifier>,
) -> Result<(), DesktopError> {
    match file_manager(connection, "ShowItems", path).await {
        Ok(()) => return Ok(()),
        Err(error) => {
            tracing::info!(%error, "no file manager shows files; asking the portal");
        }
    }
    let answer = OpenDirectoryRequest::default()
        .identifier(parent)
        .connection(Some(connection.clone()))
        .send(&opened.file)
        .await
        .and_then(|request| request.response());
    answered(answer)
}

/// Opens the directory `opened` in the file manager, by where it really
/// is, or through the portal, as the app for directories, where no file
/// manager answers.
async fn open_directory(
    connection: &Connection,
    opened: &Opened,
    parent: Option<WindowIdentifier>,
) -> Result<(), DesktopError> {
    match file_manager(connection, "ShowFolders", &opened.real).await {
        Ok(()) => Ok(()),
        Err(error) => {
            tracing::info!(%error, "no file manager opens folders; asking the portal");
            open_file(connection, &opened.file, parent, false).await
        }
    }
}

/// Calls `method` of the file manager's interface on `path`.
async fn file_manager(connection: &Connection, method: &str, path: &Path) -> zbus::Result<()> {
    let body = (vec![file_uri(path)], "");
    let call = connection.call_method(
        Some(FILE_MANAGER),
        FILE_MANAGER_PATH,
        Some(FILE_MANAGER),
        method,
        &body,
    );
    match tokio::time::timeout(FILE_MANAGER_PATIENCE, call).await {
        Ok(answer) => answer.map(drop),
        Err(_late) => Err(zbus::Error::Failure(
            "the file manager didn't answer".to_owned(),
        )),
    }
}

/// The portal's answer: done, or the user cancelled the chooser, which is
/// fine too and says nothing. A portal that answered no is told apart from
/// one that isn't there, which only installing one fixes.
fn answered(answer: Result<(), ashpd::Error>) -> Result<(), DesktopError> {
    match answer {
        Ok(())
        | Err(
            ashpd::Error::Response(ResponseError::Cancelled)
            | ashpd::Error::Portal(PortalError::Cancelled(_)),
        ) => Ok(()),
        Err(ashpd::Error::Response(ResponseError::Other)) => Err(DesktopError::Declined),
        Err(error) if portal_is_missing(&error) => Err(DesktopError::NoPortal(error)),
        Err(error) => Err(DesktopError::Refused(error)),
    }
}

/// Whether `error` says no portal answered at all.
fn portal_is_missing(error: &ashpd::Error) -> bool {
    match error {
        ashpd::Error::PortalNotFound(_) => true,
        ashpd::Error::Zbus(error) | ashpd::Error::Portal(PortalError::ZBus(error)) => {
            nobody_answered(error)
        }
        _ => false,
    }
}

/// Whether the bus says nobody answers the call.
fn nobody_answered(error: &zbus::Error) -> bool {
    match error {
        zbus::Error::MethodError(name, _, _) => NOT_THERE.contains(&name.as_str()),
        zbus::Error::FDO(error) => matches!(
            **error,
            zbus::fdo::Error::ServiceUnknown(_)
                | zbus::fdo::Error::NameHasNoOwner(_)
                | zbus::fdo::Error::UnknownMethod(_)
                | zbus::fdo::Error::UnknownInterface(_)
                | zbus::fdo::Error::UnknownObject(_)
        ),
        _ => false,
    }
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

/// `path` as a `file://` URI.
fn file_uri(path: &Path) -> String {
    format!(
        "file://{}",
        percent_encode(path.as_os_str().as_bytes(), URI_ESCAPED)
    )
}

#[cfg(test)]
mod tests;
