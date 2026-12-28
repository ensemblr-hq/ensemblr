//! `concierge share` and `concierge browser-host`: files, links and text on
//! their way to a Task's Composer in the Linux app (ADR 0039).
//!
//! Neither asks the daemon to do anything with them: a draft lives in the
//! app, not the daemon. Both start `concierge-app --share --json`, which
//! hands the Share to the app already running or becomes it, and write the
//! Share to its stdin as one JSON object, so the text and the links never
//! show in a process list:
//!
//! ```json
//! {"files": ["/an/absolute/path"], "links": ["https://…"], "text": "…",
//!  "title": "…", "task": "<a Task id>", "new": true}
//! ```
//!
//! Every key is optional; without `task` or `new` the app opens its Share
//! picker. The app checks all of it again. It answers on stdout with one
//! line, `shared` when the running app took the Share and `opened` when it
//! started the app with it, or exits non-zero with the reason on stderr.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, IsTerminal as _, Read as _};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::time::Duration;

use concierge_client::Client;
use concierge_core::{MAX_SHARED_FILES, MAX_SHARED_TEXT, Share, TaskId};
use ensemblr_base::appimage::{NO_CLEANUP, is_extracted, private_extract_env};
use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::process::Command;

use crate::task_ref::TaskRef;
use crate::{CLIENT_NAME, CliError};

/// The app's program.
const APP: &str = "concierge-app";

/// Names another program to start in place of [`APP`]; the tests point it
/// at a fake.
const APP_VARIABLE: &str = "CONCIERGE_APP";

/// How long the app may take to say it has the Share: a hand-over to a
/// running app gives up after five seconds, and starting one is quicker.
const PATIENCE: Duration = Duration::from_secs(15);

/// The largest message the browser extension may send, in bytes. A Share
/// holds far less.
const MAX_BROWSER_MESSAGE: u32 = 1024 * 1024;

/// Where a Share goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// The Share picker asks the user.
    Picker,
    /// This Task's Composer.
    Task(TaskId),
    /// A new Chat's Composer.
    NewChat,
}

/// What the app said it did with a Share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handed {
    /// The running app took it.
    Shared,
    /// It wasn't running; it started with the Share.
    Opened,
}

/// `concierge share`: shares `arguments` and `text`, or what is piped in
/// when neither is given, with the Task `task` names, a new Chat, or
/// whichever the user picks. `text` is that of `--text`, `arguments` the files
/// and links named on the command line, and `new` shares with a new Chat. The
/// daemon at `socket` is asked only for a Task named by the start of its id.
/// Returns once the app has the Share.
///
/// # Errors
///
/// The command doesn't run on this platform, there is nothing to share, a
/// file can't be shared, the Task isn't found or the app refuses.
pub(crate) async fn share(
    socket: Option<PathBuf>,
    task: Option<TaskRef>,
    new: bool,
    text: Option<String>,
    arguments: Vec<String>,
) -> Result<ExitCode, CliError> {
    if cfg!(not(target_os = "linux")) {
        return Err(CliError::Usage(
            "`concierge share` doesn't work on macOS yet; in an app's Share menu, choose \
             Concierge"
                .to_owned(),
        ));
    }
    let cwd = env::current_dir().map_err(|error| {
        CliError::Usage(format!("couldn't read the working directory: {error}"))
    })?;
    let stdin = io::stdin();
    let piped = (!stdin.is_terminal()).then(|| stdin.lock());
    let shared = gathered(&arguments, text.as_deref(), &cwd, piped)?;
    if shared.is_empty() {
        return Err(CliError::Usage(
            "nothing to share: name a file, or pass --text or pipe text in".to_owned(),
        ));
    }
    let target = match (task, new) {
        (Some(task), _) => Target::Task(resolve(socket, &task).await?),
        (None, true) => Target::NewChat,
        (None, false) => Target::Picker,
    };
    let handed = hand_over(&payload(&shared, target)).await?;
    if let Some(note) = left_out(&shared) {
        eprintln!("{note}");
    }
    eprintln!("{}", said(handed, target));
    Ok(ExitCode::SUCCESS)
}

/// The Share the command line makes: the files and links of `arguments` and
/// the `text`, or what is `piped` in (stdin, when it isn't a terminal) when
/// neither is given. Relative arguments are read against `cwd`. The Share may
/// be empty.
///
/// Piped text is the Share only when nothing else is, so a loop that shares
/// one file at a time doesn't swallow the rest of its own input.
///
/// # Errors
///
/// An argument or a file can't be shared, or stdin can't be read.
fn gathered(
    arguments: &[String],
    text: Option<&str>,
    cwd: &Path,
    piped: Option<impl io::Read>,
) -> Result<Share, CliError> {
    let mut shared = Share::new();
    for argument in arguments {
        let one = Share::from_argument(argument, cwd)
            .map_err(|error| CliError::Usage(error.to_string()))?;
        shared = shared.merged(one);
    }
    check_files(shared.files())?;
    shared = shared.with_text(text.unwrap_or_default());
    match piped {
        Some(piped) if arguments.is_empty() && text.is_none() => {
            Ok(shared.with_text(&piped_text(piped)?))
        }
        _ => Ok(shared),
    }
}

/// `concierge browser-host`: the native messaging host the browser
/// extension sends what the user right-clicked to. It reads one message per
/// right-click until the browser closes its stdin, and answers each with
/// `{"ok": true}` or `{"ok": false, "error": "…"}`. stdout carries only
/// those answers. The arguments the browser passes are ignored.
pub(crate) async fn browser_host() -> ExitCode {
    let mut stdin = io::stdin().lock();
    loop {
        let message = match read_message(&mut stdin) {
            Ok(Some(message)) => message,
            Ok(None) => return ExitCode::SUCCESS,
            Err(error) => {
                // Out of step with the browser: nothing after this can be
                // read.
                eprintln!("concierge browser-host: {error}");
                return ExitCode::FAILURE;
            }
        };
        let answer = match browser_share(&message) {
            Ok(shared) => match hand_over(&payload(&shared, Target::Picker)).await {
                Ok(_) => json!({ "ok": true }),
                Err(error) => json!({ "ok": false, "error": error.to_string() }),
            },
            Err(error) => json!({ "ok": false, "error": error }),
        };
        if let Err(error) = write_message(&mut io::stdout().lock(), &answer) {
            eprintln!("concierge browser-host: couldn't answer the browser: {error}");
            return ExitCode::FAILURE;
        }
    }
}

/// What the browser extension asked to share: a page, a link or an image by
/// its URL, or selected text with the page it came from.
fn browser_share(message: &Value) -> Result<Share, String> {
    let field = |key: &str| message.get(key).and_then(Value::as_str).unwrap_or_default();
    let linked = Share::new()
        .with_link(field("url"))
        .with_title(field("title"));
    let shared = match field("kind") {
        "page" | "link" | "image" => linked,
        "selection" => Share::new().with_text(field("text")).merged(linked),
        other => {
            return Err(format!(
                "the extension sent {other:?}, which isn't something to share"
            ));
        }
    };
    if shared.is_empty() {
        return Err("the extension sent nothing to share".to_owned());
    }
    Ok(shared)
}

/// Reads one native message: its length in four bytes of this machine's
/// byte order, then that much JSON. `None` at the end of the input.
fn read_message(input: &mut impl io::Read) -> io::Result<Option<Value>> {
    let mut length = [0_u8; 4];
    match input.read_exact(&mut length) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let length = u32::from_ne_bytes(length);
    if length > MAX_BROWSER_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the browser sent a message of {length} bytes, more than a Share takes"),
        ));
    }
    let mut body = Vec::new();
    input.take(u64::from(length)).read_to_end(&mut body)?;
    if body.len() != usize::try_from(length).unwrap_or(usize::MAX) {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Writes `message` the way [`read_message`] reads one.
fn write_message(output: &mut impl io::Write, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    let length = u32::try_from(body.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the answer is too long"))?;
    output.write_all(&length.to_ne_bytes())?;
    output.write_all(&body)?;
    output.flush()
}

/// Refuses a file that isn't there, is a directory or has a path that isn't
/// UTF-8 before the app sees it, so the user hears of it here rather than in
/// the Composer. The app is handed the paths as JSON, which can't carry other
/// bytes.
///
/// `files` are the paths to share.
///
/// # Errors
///
/// The first file that can't be shared, by name.
fn check_files(files: &[PathBuf]) -> Result<(), CliError> {
    for file in files {
        if file.to_str().is_none() {
            return Err(CliError::Usage(format!(
                "{}: the path isn't valid UTF-8, so the app can't be given it",
                file.display()
            )));
        }
        let metadata = fs::metadata(file)
            .map_err(|error| CliError::Usage(format!("{}: {error}", file.display())))?;
        if metadata.is_dir() {
            return Err(CliError::Usage(format!(
                "{} is a folder, and a folder can't go with a message",
                file.display()
            )));
        }
    }
    Ok(())
}

/// The text `piped` (stdin) holds, read no further than a Share keeps, with
/// bytes that aren't UTF-8 replaced.
///
/// # Errors
///
/// `piped` can't be read.
fn piped_text(piped: impl io::Read) -> Result<String, CliError> {
    let mut bytes = Vec::new();
    let limit = u64::try_from(MAX_SHARED_TEXT).unwrap_or(u64::MAX) + 4;
    piped
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(CliError::Stdin)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The Task `task` names, asking the daemon only for the start of an id.
async fn resolve(socket: Option<PathBuf>, task: &TaskRef) -> Result<TaskId, CliError> {
    if let Some(id) = task.id() {
        return Ok(id);
    }
    let client = match socket {
        Some(socket) => Client::connect(socket, CLIENT_NAME).await?,
        None => Client::connect_default(CLIENT_NAME).await?,
    };
    task.resolve(&client).await
}

/// The JSON `concierge-app --share --json` reads.
fn payload(shared: &Share, target: Target) -> Value {
    let mut object = Map::new();
    let files: Vec<String> = shared
        .files()
        .iter()
        .map(|file| file.to_string_lossy().into_owned())
        .collect();
    object.insert("files".to_owned(), json!(files));
    object.insert("links".to_owned(), json!(shared.links()));
    object.insert("text".to_owned(), json!(shared.text()));
    if let Some(title) = shared.title() {
        object.insert("title".to_owned(), json!(title));
    }
    match target {
        Target::Picker => {}
        Target::Task(task) => {
            object.insert("task".to_owned(), json!(task.to_string()));
        }
        Target::NewChat => {
            object.insert("new".to_owned(), json!(true));
        }
    }
    Value::Object(object)
}

/// What the Share couldn't take, for the user to hear.
fn left_out(shared: &Share) -> Option<String> {
    let left_out = shared.left_out();
    left_out.any().then(|| {
        let mut parts = Vec::new();
        if left_out.files > 0 {
            parts.push(format!(
                "{} file(s) left out: a message takes {MAX_SHARED_FILES} at most",
                left_out.files
            ));
        }
        if left_out.links > 0 {
            parts.push(format!("{} link(s) left out", left_out.links));
        }
        if left_out.text_cut {
            parts.push(format!("the text cut at {MAX_SHARED_TEXT} bytes"));
        }
        format!("Shared with {}.", parts.join(", "))
    })
}

/// Starts the app with `payload` and waits for it to say it has it.
async fn hand_over(payload: &Value) -> Result<Handed, CliError> {
    tokio::time::timeout(PATIENCE, start_and_ask(payload))
        .await
        .unwrap_or_else(|_elapsed| {
            Err(CliError::App(format!(
                "{APP} didn't say whether it took the Share; it may be older than this concierge"
            )))
        })
}

/// Starts the app and gives it `payload` without a time limit. The
/// app can outlive this terminal. Its private unpacking folder stays if it
/// opens a window. When the child exits during the Share, remove its empty
/// parent after the runtime cleans up. Closing stdin ends the Share input,
/// and an absent reply is reported with the app's error or exit status.
async fn start_and_ask(payload: &Value) -> Result<Handed, CliError> {
    let failed = CliError::App;
    let (mut command, unpack_dir) =
        app_command().map_err(|error| failed(format!("couldn't prepare {APP}: {error}")))?;
    let mut child = command
        .args(["--share", "--json"])
        .current_dir("/")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| failed(format!("couldn't start {APP}: {error}")))?;
    let unpack_dir = unpack_dir.map(tempfile::TempDir::keep);
    let body = serde_json::to_vec(payload).map_err(|error| failed(error.to_string()))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&body)
            .await
            .map_err(|error| failed(format!("couldn't give {APP} the Share: {error}")))?;
    }
    let mut line = String::new();
    if let Some(stdout) = child.stdout.take() {
        let _read = BufReader::new(stdout).read_line(&mut line).await;
    }
    match line.trim() {
        "shared" => {
            remove_empty_unpack_dir(child.wait().await.is_ok(), unpack_dir);
            Ok(Handed::Shared)
        }
        "opened" => Ok(Handed::Opened),
        _ => {
            let mut reason = String::new();
            if let Some(mut stderr) = child.stderr.take() {
                let _read = stderr.read_to_string(&mut reason).await;
            }
            let status = child.wait().await;
            remove_empty_unpack_dir(status.is_ok(), unpack_dir);
            let reason = reason.lines().last().map(str::trim).unwrap_or_default();
            Err(failed(if reason.is_empty() {
                format!("{APP} didn't take the Share ({status:?})")
            } else {
                reason.to_owned()
            }))
        }
    }
}

/// Removes the private extraction parent after the child has exited and emptied it.
fn remove_empty_unpack_dir(exited: bool, unpack_dir: Option<PathBuf>) {
    if exited
        && let Some(path) = unpack_dir
        && let Err(error) = fs::remove_dir(&path)
    {
        eprintln!(
            "couldn't remove Share extraction folder {}: {error}",
            path.display()
        );
    }
}

/// Returns the command to start the app and any private extraction
/// directory it uses. The app can start through [`APP_VARIABLE`], this
/// binary's AppImage, an adjacent binary or the app on `PATH`. In an
/// AppImage, the new runtime owns a separate mount or extraction so the
/// CLI can exit as soon as the app acknowledges the Share.
///
/// # Errors
///
/// Creating the private extraction directory failed.
fn app_command() -> io::Result<(Command, Option<tempfile::TempDir>)> {
    let set = |name: &str| env::var_os(name).filter(|value| !value.is_empty());
    if let Some(program) = set(APP_VARIABLE) {
        return Ok((Command::new(program), None));
    }
    let exe = env::current_exe().ok();
    if let (Some(appimage), Some(appdir)) = (set("APPIMAGE"), set("APPDIR"))
        && exe.as_ref().is_some_and(|exe| exe.starts_with(&appdir))
    {
        return appimage_command(
            Path::new(&appimage),
            Path::new(&appdir),
            env::var_os("TMPDIR"),
        );
    }
    let beside = exe
        .and_then(|exe| exe.parent().map(|directory| directory.join(APP)))
        .filter(|program| program.is_file());
    Ok((
        Command::new(beside.as_deref().unwrap_or_else(|| Path::new(APP))),
        None,
    ))
}

/// Runs `image` using the same launch mode as `appdir`. Returns its
/// command and, for extraction, a fresh parent directory which the
/// caller keeps alive after spawning. `AppRun` restores the caller's
/// `tmpdir` before launching the app.
///
/// # Errors
///
/// Creating the private extraction directory failed.
fn appimage_command(
    image: &Path,
    appdir: &Path,
    tmpdir: Option<OsString>,
) -> io::Result<(Command, Option<tempfile::TempDir>)> {
    let mut command = Command::new(image);
    if !is_extracted(Some(appdir.as_os_str())) {
        return Ok((command, None));
    }
    let dir = tempfile::Builder::new()
        .prefix("concierge-share-")
        .tempdir()?;
    command
        .env_remove(NO_CLEANUP)
        .envs(private_extract_env(dir.path(), tmpdir));
    Ok((command, Some(dir)))
}

/// What to tell the user once the app has the Share.
fn said(handed: Handed, target: Target) -> &'static str {
    match (target, handed) {
        (Target::Picker, Handed::Shared) => {
            "Pick a Task in Concierge's Share picker. Nothing is sent until you press Send."
        }
        (Target::Picker, Handed::Opened) => {
            "Started Concierge; pick a Task in its Share picker. Nothing is sent until you \
             press Send."
        }
        (Target::Task(_) | Target::NewChat, _) => {
            "It's in the Task's Composer in Concierge's Main window. Nothing is sent until you \
             press Send."
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::path::Path;

    use concierge_core::Share;
    use serde_json::json;

    use super::{
        Target, appimage_command, browser_share, check_files, gathered, payload, read_message,
        write_message,
    };

    #[test]
    fn piped_text_is_shared_only_when_nothing_is_named() {
        let cwd = Path::new("/nowhere");
        let link = ["https://a.example/x".to_owned()];
        let share = |arguments: &[String], text: Option<&str>| {
            gathered(arguments, text, cwd, Some(Cursor::new(b"piped words"))).unwrap()
        };

        assert_eq!(share(&[], None).text(), "piped words");
        assert_eq!(share(&[], Some("named")).text(), "named");
        assert_eq!(share(&link, None).text(), "");
        assert_eq!(share(&link, None).links(), link);

        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("notes.txt");
        std::fs::write(&file, "on disk").unwrap();
        let shared = share(&[file.display().to_string()], None);
        assert_eq!(shared.files(), [file]);
        assert_eq!(shared.text(), "");
        assert_eq!(shared.links(), [] as [String; 0]);
    }

    #[test]
    fn sharing_from_an_unpacking_appimage_starts_the_app_from_its_own_extraction() {
        let image = Path::new("/home/me/Concierge.AppImage");
        let cli_dir = Path::new("/tmp/appimage_extracted_0123");
        let (command, app_dir) = appimage_command(image, cli_dir, Some("/tmp".into())).unwrap();
        let app_dir = app_dir.unwrap();
        let envs: Vec<_> = command.as_std().get_envs().collect();

        assert_eq!(command.as_std().get_program(), image.as_os_str());
        assert_ne!(app_dir.path(), cli_dir);
        assert!(envs.contains(&("TMPDIR".as_ref(), Some(app_dir.path().as_os_str()))));
        assert!(envs.contains(&("APPIMAGE_EXTRACT_AND_RUN".as_ref(), Some("1".as_ref()))));
        assert!(envs.contains(&("NO_CLEANUP".as_ref(), None)));
    }

    #[test]
    fn a_native_message_comes_back_as_it_was_written() {
        let mut wire = Vec::new();
        write_message(
            &mut wire,
            &json!({ "kind": "page", "url": "https://a.example" }),
        )
        .unwrap();
        write_message(&mut wire, &json!({ "ok": true })).unwrap();
        let mut input = Cursor::new(wire);

        assert_eq!(
            read_message(&mut input).unwrap(),
            Some(json!({ "kind": "page", "url": "https://a.example" }))
        );
        assert_eq!(
            read_message(&mut input).unwrap(),
            Some(json!({ "ok": true }))
        );
        assert_eq!(read_message(&mut input).unwrap(), None);
    }

    #[test]
    fn a_native_message_too_long_or_cut_short_is_an_error() {
        let mut too_long = Cursor::new((2_u32 * 1024 * 1024).to_ne_bytes().to_vec());
        let mut cut = 10_u32.to_ne_bytes().to_vec();
        cut.extend_from_slice(b"{}");

        assert!(read_message(&mut too_long).is_err());
        assert!(read_message(&mut Cursor::new(cut)).is_err());
    }

    #[test]
    fn the_extension_shares_pages_links_and_images_by_url_and_selections_as_text() {
        let page = browser_share(&json!({
            "kind": "page", "url": "https://a.example/x", "title": "A page"
        }))
        .unwrap();
        let selection = browser_share(&json!({
            "kind": "selection", "text": "some words", "url": "https://a.example/x",
            "title": "A page"
        }))
        .unwrap();

        assert_eq!(page.draft_text(), "A page\nhttps://a.example/x");
        assert_eq!(
            selection.draft_text(),
            "some words\n\nA page\nhttps://a.example/x"
        );
        assert_eq!(page.files(), Vec::<std::path::PathBuf>::new());
    }

    #[test]
    fn the_extension_cant_share_files_or_nothing() {
        assert!(browser_share(&json!({ "kind": "file", "url": "/etc/passwd" })).is_err());
        assert!(browser_share(&json!({ "kind": "page", "url": "javascript:x" })).is_err());
        assert!(browser_share(&json!({ "kind": "selection" })).is_err());
    }

    #[test]
    fn the_payload_names_the_target_only_when_there_is_one() {
        let shared = Share::new().with_file("/tmp/a").with_text("hi");
        let task = "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap();

        assert_eq!(
            payload(&shared, Target::Picker),
            json!({ "files": ["/tmp/a"], "links": [], "text": "hi" })
        );
        assert_eq!(
            payload(&shared, Target::Task(task))["task"],
            "0190f0e2-6c1e-7b1a-9f00-000000000001"
        );
        assert_eq!(payload(&shared, Target::NewChat)["new"], true);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_the_app_cant_be_given_as_utf_8_is_refused() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        use std::path::PathBuf;

        let file = PathBuf::from(OsStr::from_bytes(b"/tmp/\xff/notes.txt"));

        let refused = check_files(&[file]).unwrap_err();

        assert!(refused.to_string().contains("UTF-8"), "{refused}");
    }
}
