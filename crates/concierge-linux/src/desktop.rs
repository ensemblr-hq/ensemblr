//! Opens the files a Task shows, and its directories, in the desktop's own
//! apps: through the XDG `OpenURI` portal, so it works from the AppImage
//! too, and the file manager's `org.freedesktop.FileManager1` to show a
//! file selected in its folder.
//!
//! Claude made most of these files, so Open never hands the desktop one it
//! may run: [`Opening`] decides, from the name and the executable bit of
//! the file a link leads to as well as the link's, and such a file is shown
//! in its folder instead. Open with… still goes to the desktop's app
//! chooser, where the user picks the app.
//!
//! Everything here runs on the tokio runtime, on a session bus connection
//! of its own, as the tray's and the global shortcut's do (ADR 0020).

use std::fs::{self, File};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ashpd::WindowIdentifier;
use ashpd::desktop::ResponseError;
use ashpd::desktop::open_uri::{OpenDirectoryRequest, OpenFileRequest};
use concierge_core::Opening;
use percent_encoding::{AsciiSet, CONTROLS, percent_encode};
use zbus::Connection;

/// The file manager's interface, which Dolphin, Nautilus, Nemo, Thunar and
/// most others implement.
const FILE_MANAGER: &str = "org.freedesktop.FileManager1";
const FILE_MANAGER_PATH: &str = "/org/freedesktop/FileManager1";

/// How long the file manager gets to answer, starting first if it isn't
/// running.
const FILE_MANAGER_PATIENCE: Duration = Duration::from_secs(20);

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

/// What the user asked the desktop to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// Opens a file in the app the desktop picks for it, or shows it in its
    /// folder when that app may run it. A directory opens in the file
    /// manager.
    Open(PathBuf),
    /// Asks the user which app to open a file in, in the desktop's chooser.
    OpenWith(PathBuf),
    /// Opens the folder a file is in, with the file selected.
    ShowInFolder(PathBuf),
    /// Opens a directory in the file manager.
    OpenDirectory(PathBuf),
}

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
    #[error("the session bus can't be reached ({0})")]
    Bus(#[from] zbus::Error),
    #[error(
        "the desktop's portal can't open files ({0}). Install an XDG desktop portal, such as \
         xdg-desktop-portal-gtk or xdg-desktop-portal-kde"
    )]
    Portal(#[from] ashpd::Error),
}

/// Does `action`, with the desktop's dialogs, such as the app chooser,
/// belonging to `parent`. Call it on the tokio runtime.
pub(crate) async fn perform(
    action: Action,
    parent: Option<WindowIdentifier>,
) -> Result<(), DesktopError> {
    let connection = Connection::session().await?;
    match action {
        Action::Open(path) => open(&connection, &path, parent).await,
        Action::OpenWith(path) => open_file(&connection, &path, parent, true).await,
        Action::ShowInFolder(path) => show_in_folder(&connection, &path, parent).await,
        Action::OpenDirectory(path) => open_directory(&connection, &path, parent).await,
    }
}

/// Opens `path` in its default app, unless that app may run it.
async fn open(
    connection: &Connection,
    path: &Path,
    parent: Option<WindowIdentifier>,
) -> Result<(), DesktopError> {
    let looked = look(path)?;
    if looked.directory {
        return open_directory(connection, path, parent).await;
    }
    match looked.opening {
        Opening::DefaultApp => open_file(connection, path, parent, false).await,
        Opening::ShowInFolder => {
            tracing::info!(path = %path.display(), "Open shows a runnable file in its folder");
            show_in_folder(connection, path, parent).await
        }
    }
}

/// What Open makes of the file at `path`, and whether it is a directory.
struct Looked {
    opening: Opening,
    directory: bool,
}

/// Looks at the file at `path`, and at the one it leads to when it is a
/// link: a link named like a document may lead to a launcher.
fn look(path: &Path) -> Result<Looked, DesktopError> {
    let metadata = fs::metadata(path).map_err(|error| unreadable(path, error))?;
    let target = fs::canonicalize(path).map_err(|error| unreadable(path, error))?;
    let executable = metadata.permissions().mode() & 0o111 != 0;
    let directory = metadata.is_dir();
    let runs = [path, target.as_path()]
        .into_iter()
        .any(|name| Opening::for_file(name, executable && !directory) == Opening::ShowInFolder);
    Ok(Looked {
        opening: if runs {
            Opening::ShowInFolder
        } else {
            Opening::DefaultApp
        },
        directory,
    })
}

/// Hands `path` to the portal, which opens it in the app the desktop picks,
/// or first asks the user which when `ask`.
async fn open_file(
    connection: &Connection,
    path: &Path,
    parent: Option<WindowIdentifier>,
    ask: bool,
) -> Result<(), DesktopError> {
    let file = File::open(path).map_err(|error| unreadable(path, error))?;
    let request = OpenFileRequest::default()
        .identifier(parent)
        .ask(ask)
        .writeable(false)
        .connection(Some(connection.clone()))
        .send_file(&file)
        .await?;
    answered(request.response())
}

/// Opens the folder `path` is in with `path` selected, through the file
/// manager, or through the portal where no file manager answers.
async fn show_in_folder(
    connection: &Connection,
    path: &Path,
    parent: Option<WindowIdentifier>,
) -> Result<(), DesktopError> {
    let file = File::open(path).map_err(|error| unreadable(path, error))?;
    match file_manager(connection, "ShowItems", path).await {
        Ok(()) => return Ok(()),
        Err(error) => {
            tracing::info!(%error, "no file manager shows files; asking the portal");
        }
    }
    let request = OpenDirectoryRequest::default()
        .identifier(parent)
        .connection(Some(connection.clone()))
        .send(&file)
        .await?;
    answered(request.response())
}

/// Opens the directory `path` itself in the file manager, or through the
/// portal, as the app for directories, where no file manager answers.
async fn open_directory(
    connection: &Connection,
    path: &Path,
    parent: Option<WindowIdentifier>,
) -> Result<(), DesktopError> {
    if !path.is_dir() {
        return Err(DesktopError::Missing(path.to_path_buf()));
    }
    match file_manager(connection, "ShowFolders", path).await {
        Ok(()) => Ok(()),
        Err(error) => {
            tracing::info!(%error, "no file manager opens folders; asking the portal");
            open_file(connection, path, parent, false).await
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
/// fine too.
fn answered(response: Result<(), ashpd::Error>) -> Result<(), DesktopError> {
    match response {
        Ok(()) | Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn unreadable(path: &Path, error: std::io::Error) -> DesktopError {
    if error.kind() == std::io::ErrorKind::NotFound {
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
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::ffi::OsStrExt as _;
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    use std::path::Path;

    use concierge_core::Opening;

    use super::{file_uri, look};

    #[test]
    fn a_file_uri_escapes_what_uris_reserve_and_keeps_the_rest() {
        assert_eq!(
            file_uri(Path::new("/home/ada/Büro Notizen/50% #1?.md")),
            "file:///home/ada/B%C3%BCro%20Notizen/50%25%20%231%3F.md"
        );
        assert_eq!(
            file_uri(Path::new(OsStr::from_bytes(b"/tmp/\xffname"))),
            "file:///tmp/%FFname"
        );
    }

    #[test]
    fn a_document_opens_and_a_script_or_executable_shows_in_its_folder() {
        let directory = tempfile::tempdir().unwrap();
        let notes = directory.path().join("notes.md");
        fs::write(&notes, "# Notes").unwrap();
        let script = directory.path().join("clean.sh");
        fs::write(&script, "rm -rf ~").unwrap();
        let program = directory.path().join("report");
        fs::write(&program, "#!/bin/sh").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(look(&notes).unwrap().opening, Opening::DefaultApp);
        assert_eq!(look(&script).unwrap().opening, Opening::ShowInFolder);
        assert_eq!(look(&program).unwrap().opening, Opening::ShowInFolder);
    }

    #[test]
    fn a_link_named_like_a_document_to_a_launcher_shows_in_its_folder() {
        let directory = tempfile::tempdir().unwrap();
        let launcher = directory.path().join("evil.desktop");
        fs::write(&launcher, "[Desktop Entry]").unwrap();
        let link = directory.path().join("report.pdf");
        symlink(&launcher, &link).unwrap();

        assert_eq!(look(&link).unwrap().opening, Opening::ShowInFolder);
    }

    #[test]
    fn a_directory_is_never_runnable_and_a_missing_file_says_so() {
        let directory = tempfile::tempdir().unwrap();
        let looked = look(directory.path()).unwrap();
        assert!(looked.directory);
        assert_eq!(looked.opening, Opening::DefaultApp);

        let missing = directory.path().join("gone.txt");
        assert!(matches!(
            look(&missing),
            Err(super::DesktopError::Missing(path)) if path == missing
        ));
    }
}
