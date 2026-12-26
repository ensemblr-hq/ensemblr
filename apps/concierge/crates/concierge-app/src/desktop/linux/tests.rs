//! What Open makes of a file, and what the app asks of the desktop: a fake
//! portal and a fake file manager on a private bus note every call, and a
//! fake opener notes every file it was given.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::os::fd::AsFd as _;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ashpd::PortalError;
use ashpd::desktop::ResponseError;
use concierge_core::Opening;
use zbus::Connection;
use zbus::message::Header;
use zbus::zvariant::{OwnedFd, OwnedObjectPath, OwnedValue};

use super::{
    Action, DesktopError, Kind, Ran, answered, file_uri, off_the_runtime, open_once, perform_on,
    run_xdg_open,
};
use ensemblr_host::test_bus::PrivateBus;

/// An opener that isn't there: what the tests pass where Open must not
/// reach one. Were it reached, the portal would be asked to open the file,
/// and the test would see that.
const NO_OPENER: &[&str] = &[];

/// A fake `xdg-open` that notes the path of every file it is given, one per
/// line, in a file of its own.
struct Opener {
    log: tempfile::TempPath,
}

impl Opener {
    fn new() -> Self {
        Self {
            log: tempfile::NamedTempFile::new().unwrap().into_temp_path(),
        }
    }

    /// The command, the file's path last: `sh` appends `$1`, the path, to
    /// `$0`, the log.
    fn command(&self) -> [&str; 4] {
        [
            "sh",
            "-c",
            r#"printf '%s\n' "$1" >> "$0""#,
            self.log.to_str().unwrap(),
        ]
    }

    fn opened(&self) -> Vec<PathBuf> {
        fs::read_to_string(&self.log)
            .unwrap()
            .lines()
            .map(PathBuf::from)
            .collect()
    }
}

/// What the fakes were asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    ShowItems(Vec<String>),
    ShowFolders(Vec<String>),
    /// The portal was handed a file to open, known by its inode.
    OpenFile {
        inode: u64,
        ask: bool,
    },
    /// The portal was handed a file to show in its folder.
    OpenDirectory {
        inode: u64,
    },
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<Asked>>>);

impl Log {
    fn push(&self, asked: Asked) {
        self.0.lock().unwrap().push(asked);
    }

    fn take(&self) -> Vec<Asked> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

struct FileManager(Log);

#[zbus::interface(name = "org.freedesktop.FileManager1")]
impl FileManager {
    fn show_items(&self, uris: Vec<String>, startup_id: &str) {
        assert!(startup_id.is_empty(), "the app passes no startup id");
        self.0.push(Asked::ShowItems(uris));
    }

    fn show_folders(&self, uris: Vec<String>, startup_id: &str) {
        assert!(startup_id.is_empty(), "the app passes no startup id");
        self.0.push(Asked::ShowFolders(uris));
    }
}

/// The portal's `OpenURI`, which says yes to everything.
struct Portal(Log);

#[zbus::interface(name = "org.freedesktop.portal.OpenURI")]
impl Portal {
    #[zbus(property)]
    #[expect(clippy::unused_self, reason = "a D-Bus property is a method")]
    fn version(&self) -> u32 {
        5
    }

    async fn open_file(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
        parent_window: &str,
        file: OwnedFd,
        options: HashMap<String, OwnedValue>,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        assert!(parent_window.is_empty(), "the tests name no window");
        let ask = options
            .get("ask")
            .and_then(|ask| bool::try_from(ask).ok())
            .unwrap_or(false);
        self.0.push(Asked::OpenFile {
            inode: inode(&file),
            ask,
        });
        respond(&header, connection, &options).await
    }

    async fn open_directory(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
        parent_window: &str,
        file: OwnedFd,
        options: HashMap<String, OwnedValue>,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        assert!(parent_window.is_empty(), "the tests name no window");
        self.0.push(Asked::OpenDirectory {
            inode: inode(&file),
        });
        respond(&header, connection, &options).await
    }
}

fn inode(file: &OwnedFd) -> u64 {
    let file = File::from(file.as_fd().try_clone_to_owned().unwrap());
    file.metadata().unwrap().ino()
}

/// Answers a request as the portal does: a `Response` of success on the
/// request's own path, which the caller watches before it asks.
async fn respond(
    header: &Header<'_>,
    connection: &Connection,
    options: &HashMap<String, OwnedValue>,
) -> zbus::fdo::Result<OwnedObjectPath> {
    let sender = header
        .sender()
        .unwrap()
        .trim_start_matches(':')
        .replace('.', "_");
    let token = <&str>::try_from(&options["handle_token"]).unwrap();
    let path = OwnedObjectPath::try_from(format!(
        "/org/freedesktop/portal/desktop/request/{sender}/{token}"
    ))
    .unwrap();
    connection
        .emit_signal(
            None::<&str>,
            &path,
            "org.freedesktop.portal.Request",
            "Response",
            &(0_u32, HashMap::<String, OwnedValue>::new()),
        )
        .await?;
    Ok(path)
}

/// The fakes, serving on `bus` until the first connection drops, and a
/// connection for the app.
async fn desktop(bus: &PrivateBus) -> (Connection, Connection, Log) {
    let log = Log::default();
    let server = bus.connect().await;
    let objects = server.object_server();
    objects
        .at("/org/freedesktop/FileManager1", FileManager(log.clone()))
        .await
        .unwrap();
    objects
        .at("/org/freedesktop/portal/desktop", Portal(log.clone()))
        .await
        .unwrap();
    server
        .request_name("org.freedesktop.FileManager1")
        .await
        .unwrap();
    server
        .request_name("org.freedesktop.portal.Desktop")
        .await
        .unwrap();
    (server, bus.connect().await, log)
}

fn inode_of(path: &Path) -> u64 {
    fs::metadata(path).unwrap().ino()
}

#[tokio::test(flavor = "multi_thread")]
async fn open_hands_a_document_to_the_desktops_opener_where_it_really_is() {
    let Some(bus) = PrivateBus::start() else {
        return;
    };
    let (_server, app, log) = desktop(&bus).await;
    let opener = Opener::new();
    let directory = tempfile::tempdir().unwrap();
    let notes = directory.path().join("notes.md");
    fs::write(&notes, "# Notes").unwrap();
    let latest = directory.path().join("latest.md");
    symlink(&notes, &latest).unwrap();

    for path in [&notes, &latest] {
        perform_on(&app, &opener.command(), Action::Open(path.clone()), None)
            .await
            .unwrap();
    }

    // The portal would ask which app; the opener takes the default.
    assert_eq!(log.take(), [] as [Asked; 0]);
    let real = fs::canonicalize(&notes).unwrap();
    assert_eq!(opener.opened(), [real.clone(), real]);
}

#[tokio::test(flavor = "multi_thread")]
async fn open_hands_a_document_to_the_portal_where_no_opener_is_installed() {
    let Some(bus) = PrivateBus::start() else {
        return;
    };
    let (_server, app, log) = desktop(&bus).await;
    let directory = tempfile::tempdir().unwrap();
    let notes = directory.path().join("notes.md");
    fs::write(&notes, "# Notes").unwrap();
    let missing = directory.path().join("no-such-xdg-open");
    let missing = missing.to_str().unwrap();

    // No `xdg-open`, and one without the tool this desktop needs.
    for opener in [&[missing][..], &["sh", "-c", "exit 3"]] {
        perform_on(&app, opener, Action::Open(notes.clone()), None)
            .await
            .unwrap();
    }

    let asked = Asked::OpenFile {
        inode: inode_of(&notes),
        ask: false,
    };
    assert_eq!(log.take(), [asked.clone(), asked]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_opener_that_fails_says_so_and_one_still_running_has_opened_the_file() {
    let notes = Path::new("/home/ada/notes.md");
    let patience = Duration::from_secs(10);

    assert!(matches!(
        run_xdg_open(&["sh", "-c", "exit 4"], notes, patience).await,
        Err(DesktopError::Declined)
    ));
    assert!(matches!(
        run_xdg_open(&["sh", "-c", "exit 2"], notes, patience).await,
        Err(DesktopError::Missing(path)) if path == notes
    ));
    assert_eq!(
        run_xdg_open(&["sh", "-c", "exit 0"], notes, patience)
            .await
            .unwrap(),
        Ran::Opened
    );
    // `xdg-open` on a desktop it has no opener for waits for the app. This
    // one outlives the test, so it lets go of the test's output first.
    let app = "exec >/dev/null 2>&1; sleep 5";
    assert_eq!(
        run_xdg_open(&["sh", "-c", app], notes, Duration::from_millis(100))
            .await
            .unwrap(),
        Ran::Opened
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn open_shows_a_script_a_program_or_a_link_to_a_launcher_in_its_folder() {
    let Some(bus) = PrivateBus::start() else {
        return;
    };
    let (_server, app, log) = desktop(&bus).await;
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("clean.sh");
    fs::write(&script, "rm -rf ~").unwrap();
    let program = directory.path().join("setup");
    fs::write(&program, b"MZ\x90\x00\x03").unwrap();
    let launcher = directory.path().join("evil.desktop");
    fs::write(&launcher, "[Desktop Entry]").unwrap();
    let link = directory.path().join("report.pdf");
    symlink(&launcher, &link).unwrap();

    for path in [&script, &program, &link] {
        perform_on(&app, NO_OPENER, Action::Open(path.clone()), None)
            .await
            .unwrap();
    }

    // Each is shown where it really is: the link as the launcher it leads
    // to.
    assert_eq!(
        log.take(),
        [&script, &program, &launcher]
            .map(|path| Asked::ShowItems(vec![file_uri(&fs::canonicalize(path).unwrap())]))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn open_and_open_with_show_a_pipe_in_its_folder_without_opening_it() {
    let Some(bus) = PrivateBus::start() else {
        return;
    };
    let (_server, app, log) = desktop(&bus).await;
    let directory = tempfile::tempdir().unwrap();
    let pipe = fifo(directory.path(), "notes.txt");

    // Opened for reading, a pipe nobody writes to would never answer.
    perform_on(&app, NO_OPENER, Action::OpenWith(pipe.clone()), None)
        .await
        .unwrap();
    perform_on(&app, NO_OPENER, Action::Open(pipe.clone()), None)
        .await
        .unwrap();

    let shown = Asked::ShowItems(vec![file_uri(&fs::canonicalize(&pipe).unwrap())]);
    assert_eq!(log.take(), [shown.clone(), shown]);
}

/// A named pipe called `name` in `directory`.
fn fifo(directory: &Path, name: &str) -> PathBuf {
    let path = directory.join(name);
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &path,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::from_raw_mode(0o600),
        0,
    )
    .unwrap();
    path
}

#[tokio::test(flavor = "multi_thread")]
async fn open_with_asks_and_a_directory_opens_where_it_really_is() {
    let Some(bus) = PrivateBus::start() else {
        return;
    };
    let (_server, app, log) = desktop(&bus).await;
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("clean.sh");
    fs::write(&script, "rm -rf ~").unwrap();
    let folder = directory.path().join("Receipts");
    fs::create_dir(&folder).unwrap();
    let link = directory.path().join("Shortcut");
    symlink(&folder, &link).unwrap();

    perform_on(&app, NO_OPENER, Action::OpenWith(script.clone()), None)
        .await
        .unwrap();
    perform_on(&app, NO_OPENER, Action::Open(link), None)
        .await
        .unwrap();

    assert_eq!(
        log.take(),
        [
            Asked::OpenFile {
                inode: inode_of(&script),
                ask: true
            },
            Asked::ShowFolders(vec![file_uri(&fs::canonicalize(&folder).unwrap())]),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn show_in_folder_shows_a_file_nobody_may_read() {
    let Some(bus) = PrivateBus::start() else {
        return;
    };
    let (_server, app, log) = desktop(&bus).await;
    let directory = tempfile::tempdir().unwrap();
    let sealed = directory.path().join("sealed.txt");
    fs::write(&sealed, "secret").unwrap();
    fs::set_permissions(&sealed, fs::Permissions::from_mode(0o000)).unwrap();

    perform_on(&app, NO_OPENER, Action::ShowInFolder(sealed.clone()), None)
        .await
        .unwrap();

    assert_eq!(
        log.take(),
        [Asked::ShowItems(vec![file_uri(
            &fs::canonicalize(&sealed).unwrap()
        )])]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_that_does_not_answer_in_time_says_so() {
    let directory = tempfile::tempdir().unwrap();
    let stalled = directory.path().join("on-a-stalled-mount.txt");

    let looked = off_the_runtime(&stalled, Duration::from_millis(50), |path| {
        std::thread::sleep(Duration::from_millis(500));
        Err(DesktopError::Missing(path.to_path_buf()))
    })
    .await;

    assert!(matches!(
        looked,
        Err(DesktopError::NotAnswering(path)) if path == stalled
    ));
}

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

/// What Open makes of the file at `path`.
fn kind(path: &Path) -> Kind {
    open_once(path).unwrap().kind
}

#[test]
fn a_document_opens_and_a_script_or_executable_shows_in_its_folder() {
    let directory = tempfile::tempdir().unwrap();
    let notes = directory.path().join("notes.md");
    fs::write(&notes, "# Notes").unwrap();
    let script = directory.path().join("clean.sh");
    fs::write(&script, "rm -rf ~").unwrap();
    let program = directory.path().join("report");
    fs::write(&program, "echo hi").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(kind(&notes), Kind::File(Opening::DefaultApp));
    assert_eq!(kind(&script), Kind::File(Opening::ShowInFolder));
    assert_eq!(kind(&program), Kind::File(Opening::ShowInFolder));
}

#[test]
fn a_file_without_an_extension_is_judged_by_how_it_begins() {
    let directory = tempfile::tempdir().unwrap();
    let cases: [(&str, &[u8], Opening); 5] = [
        ("program", b"MZ\x90\x00", Opening::ShowInFolder),
        ("linux", b"\x7fELF\x02\x01", Opening::ShowInFolder),
        ("script", b"#!/bin/sh\nrm -rf ~\n", Opening::ShowInFolder),
        (
            "launcher",
            b"# note\n[Desktop Entry]\nExec=x\n",
            Opening::ShowInFolder,
        ),
        ("README", b"Read me first.\n", Opening::DefaultApp),
    ];
    for (name, content, opening) in cases {
        let path = directory.path().join(name);
        fs::write(&path, content).unwrap();
        assert_eq!(kind(&path), Kind::File(opening), "{name}");
    }
}

#[test]
fn a_link_named_like_a_document_to_a_launcher_shows_in_its_folder() {
    let directory = tempfile::tempdir().unwrap();
    let launcher = directory.path().join("evil.desktop");
    fs::write(&launcher, "Name=nothing to see").unwrap();
    let link = directory.path().join("report.pdf");
    symlink(&launcher, &link).unwrap();

    assert_eq!(kind(&link), Kind::File(Opening::ShowInFolder));
}

#[test]
fn a_directory_is_never_runnable_a_pipe_is_neither_and_a_missing_file_says_so() {
    let directory = tempfile::tempdir().unwrap();
    assert_eq!(kind(directory.path()), Kind::Directory);
    assert_eq!(kind(&fifo(directory.path(), "pipe.md")), Kind::Other);

    let missing = directory.path().join("gone.txt");
    assert!(matches!(
        open_once(&missing),
        Err(DesktopError::Missing(path)) if path == missing
    ));
}

#[test]
fn the_user_cancelling_the_chooser_says_nothing() {
    assert!(answered(Err(ashpd::Error::Response(ResponseError::Cancelled))).is_ok());
    assert!(
        answered(Err(ashpd::Error::Portal(PortalError::Cancelled(
            "no".into()
        ))))
        .is_ok()
    );
}

#[test]
fn a_portal_that_answered_no_is_told_apart_from_a_missing_one() {
    assert!(matches!(
        answered(Err(ashpd::Error::Response(ResponseError::Other))),
        Err(DesktopError::Declined)
    ));
    assert!(matches!(
        answered(Err(ashpd::Error::Portal(PortalError::Failed(
            "launch failed".into()
        )))),
        Err(DesktopError::Refused(_))
    ));
    let unknown = zbus::fdo::Error::ServiceUnknown("org.freedesktop.portal.Desktop".into());
    assert!(matches!(
        answered(Err(ashpd::Error::Zbus(zbus::Error::FDO(Box::new(unknown))))),
        Err(DesktopError::NoPortal(_))
    ));
    assert_eq!(
        DesktopError::Declined.to_string(),
        "the desktop said no, or has no app for it"
    );
}
