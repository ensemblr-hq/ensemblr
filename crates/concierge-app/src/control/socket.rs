//! The single instance over a Unix socket, as macOS runs it (ADR 0063).
//!
//! The owner holds an exclusive lock on [`LOCK`] in the app's data
//! directory and listens on [`SOCKET`] beside it, which only the user may
//! reach. The lock, not the socket, says who owns: the system lets go of it
//! however the owner exits, so a socket a crashed app left behind is
//! replaced, never trusted.
//!
//! A second launch that finds the lock taken connects, writes one request
//! as a line of JSON and reads one line back: `ok`, or why the owner
//! refused. A request is one of:
//!
//! - `{"activate": "quick-panel"}`, with "main", "quick-panel" or
//!   "share-selection";
//! - `{"share": {"files": [], "links": [], "text": "", "title": "",
//!   "task": "<Task id>", "new": true}}`, every key optional, and `task` or
//!   `new` skipping the Share picker;
//! - `{"open_task": "<Task id>"}`, what a click on one of the daemon's
//!   notifications asks for on Linux (ADR 0049). Nothing sends it on macOS
//!   yet: the daemon's notifications only log there.
//!
//! The owner checks all of it again, and gives a request [`READ_PATIENCE`]
//! and [`MAX_LINE_BYTES`], so a client that stalls or floods it is cut off.
//! It is plain Unix, so its tests run on Linux too; only macOS uses it.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions, TryLockError};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};
use tokio::io::{
    AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWriteExt as _, BufReader,
};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc::{self, UnboundedSender};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use super::{Action, Claim, Forward, ShareFields};
use crate::command::{Received, Source, UiCommand};

/// The socket the owner listens on, in the app's data directory.
pub(super) const SOCKET: &str = "app.sock";

/// The file whose lock says who owns, beside the socket.
pub(super) const LOCK: &str = "app.lock";

/// The longest request, or answer, read. A Share holds at most a few files
/// and links and some text; past this it isn't one.
const MAX_LINE_BYTES: u64 = 1 << 20;

/// How long the owner waits for a request, and for it to take the answer.
const READ_PATIENCE: Duration = Duration::from_secs(2);

/// How long a second launch waits for the owner to answer.
pub(super) const FORWARD_PATIENCE: Duration = Duration::from_secs(5);

/// How often a second launch tries the socket again while the owner, which
/// took the lock a moment ago, isn't listening yet; and how long the owner
/// rests after a failed accept.
const RETRY_EVERY: Duration = Duration::from_millis(50);

/// The answer to a request the owner took.
const OK: &str = "ok";

/// What the owner keeps while it serves. Dropped, it stops listening,
/// removes its socket and lets go of the lock.
#[derive(Debug)]
pub(crate) struct Listening {
    serving: JoinHandle<()>,
    socket: PathBuf,
    /// Dropped after the socket is gone, so the next owner never finds it.
    _lock: File,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.serving.abort();
        if let Err(error) = fs::remove_file(&self.socket)
            && error.kind() != ErrorKind::NotFound
        {
            tracing::debug!(%error, socket = %self.socket.display(), "couldn't remove the app's socket");
        }
    }
}

/// Takes the single instance in `directory`, or hands `forward` to whoever
/// has it, waiting up to `patience` for an answer. Run it on the tokio
/// runtime.
pub(super) async fn claim_in(
    directory: &Path,
    forward: Option<Forward>,
    patience: Duration,
) -> Claim<Listening> {
    if let Err(error) = DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
    {
        return Claim::Alone(format!("{} can't be made ({error})", directory.display()));
    }
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(directory.join(LOCK));
    let lock = match lock {
        Ok(lock) => lock,
        Err(error) => {
            return Claim::Alone(format!("the app's lock file can't be opened ({error})"));
        }
    };
    match lock.try_lock() {
        Ok(()) => listen(&directory.join(SOCKET), lock),
        Err(TryLockError::WouldBlock) => {
            hand_over(&directory.join(SOCKET), forward, patience).await
        }
        Err(TryLockError::Error(error)) => {
            Claim::Alone(format!("the app's lock can't be taken ({error})"))
        }
    }
}

/// Listens on `socket`, holding `lock`. Whatever is at `socket` was left by
/// an owner that is gone: the lock is this process's now.
fn listen(socket: &Path, lock: File) -> Claim<Listening> {
    match fs::remove_file(socket) {
        Ok(()) => tracing::debug!(socket = %socket.display(), "replaced a stale socket"),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Claim::Alone(format!("a stale socket can't be removed ({error})")),
    }
    let listener = match UnixListener::bind(socket) {
        Ok(listener) => listener,
        Err(error) => return Claim::Alone(format!("the app's socket can't be opened ({error})")),
    };
    if let Err(error) = fs::set_permissions(socket, Permissions::from_mode(0o600)) {
        let _removed = fs::remove_file(socket);
        return Claim::Alone(format!("the app's socket can't be kept private ({error})"));
    }
    let (sender, commands) = mpsc::unbounded_channel();
    Claim::Owner {
        connection: Listening {
            serving: tokio::spawn(serve(listener, sender)),
            socket: socket.to_path_buf(),
            _lock: lock,
        },
        commands,
    }
}

/// Answers every client until nobody takes the commands any more.
async fn serve(listener: UnixListener, commands: UnboundedSender<Received>) {
    loop {
        tokio::select! {
            () = commands.closed() => return,
            accepted = listener.accept() => match accepted {
                Ok((stream, _address)) => {
                    tokio::spawn(answer(stream, commands.clone()));
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't accept a launch on the app's socket");
                    sleep(RETRY_EVERY).await;
                }
            },
        }
    }
}

/// Reads one request from `stream`, hands it on and says how that went.
async fn answer(mut stream: UnixStream, commands: UnboundedSender<Received>) {
    let reply = match timeout(READ_PATIENCE, read_line(&mut stream)).await {
        Ok(Ok(line)) => match receive(&line, &commands) {
            Ok(()) => OK.to_owned(),
            Err(reason) => reason,
        },
        Ok(Err(error)) => format!("the request couldn't be read ({error})"),
        Err(_late) => "the request took too long".to_owned(),
    };
    let reply = format!("{}\n", reply.replace(['\n', '\r'], " "));
    match timeout(READ_PATIENCE, stream.write_all(reply.as_bytes())).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::debug!(%error, "a launch went before its answer"),
        Err(_late) => tracing::debug!("a launch didn't take its answer"),
    }
}

/// Hands the command `line` asks for to the UI.
fn receive(line: &str, commands: &UnboundedSender<Received>) -> Result<(), String> {
    let command = command_from_line(line)?;
    tracing::debug!(?command, "asked over the app's socket");
    commands
        .send(Received::now(command, Source::SecondLaunch))
        .map_err(|_closed| "Concierge is quitting.".to_owned())
}

/// Asks the owner listening on `socket` to do `forward`.
async fn hand_over(
    socket: &Path,
    forward: Option<Forward>,
    patience: Duration,
) -> Claim<Listening> {
    let Some(forward) = forward else {
        return Claim::Forwarded;
    };
    match timeout(patience, ask(socket, &request_line(&forward))).await {
        Ok(Ok(reply)) if reply == OK => Claim::Forwarded,
        Ok(Ok(reply)) if reply.is_empty() => Claim::Refused("it didn't answer".to_owned()),
        Ok(Ok(reply)) => Claim::Refused(reply),
        Ok(Err(error)) => Claim::Refused(error.to_string()),
        Err(_late) => Claim::Refused("it didn't answer".to_owned()),
    }
}

/// Writes `line` to the owner and reads its answer.
async fn ask(socket: &Path, line: &str) -> io::Result<String> {
    let mut stream = connect(socket).await?;
    stream.write_all(line.as_bytes()).await?;
    read_line(&mut stream).await
}

/// Connects to `socket`, trying again while nobody listens there yet: the
/// owner takes the lock a moment before it listens.
async fn connect(socket: &Path) -> io::Result<UnixStream> {
    loop {
        match UnixStream::connect(socket).await {
            Ok(stream) => return Ok(stream),
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) =>
            {
                sleep(RETRY_EVERY).await;
            }
            Err(error) => return Err(error),
        }
    }
}

/// One line from `stream`, without its end, refused past
/// [`MAX_LINE_BYTES`] or when it isn't UTF-8. Empty when the other end
/// closed first.
async fn read_line(stream: impl AsyncRead + Unpin) -> io::Result<String> {
    let mut line = Vec::new();
    BufReader::new(stream.take(MAX_LINE_BYTES + 1))
        .read_until(b'\n', &mut line)
        .await?;
    if u64::try_from(line.len()).unwrap_or(u64::MAX) > MAX_LINE_BYTES {
        return Err(io::Error::new(ErrorKind::InvalidData, "it is too long"));
    }
    let line = String::from_utf8(line)
        .map_err(|_| io::Error::new(ErrorKind::InvalidData, "it isn't UTF-8"))?;
    Ok(line.trim_end_matches(['\n', '\r']).to_owned())
}

/// The line that asks the owner to do `forward`.
fn request_line(forward: &Forward) -> String {
    let request = match forward {
        Forward::Activate(action) => json!({ "activate": action.name() }),
        Forward::Share(request) => {
            let fields = ShareFields::of(request);
            let mut share = Map::from_iter([
                ("files".to_owned(), json!(fields.files)),
                ("links".to_owned(), json!(fields.links)),
                ("text".to_owned(), json!(fields.text)),
            ]);
            if !fields.title.is_empty() {
                share.insert("title".to_owned(), json!(fields.title));
            }
            if let Some(task) = fields.task {
                share.insert("task".to_owned(), json!(task));
            }
            if fields.new {
                share.insert("new".to_owned(), json!(true));
            }
            json!({ "share": share })
        }
    };
    format!("{request}\n")
}

/// What the request `line` asks the UI to do, checked again, or why the
/// owner refuses it. Keys it doesn't know are ignored.
fn command_from_line(line: &str) -> Result<UiCommand, String> {
    let request: Map<String, Value> =
        serde_json::from_str(line).map_err(|error| format!("the request isn't JSON ({error})"))?;
    if let Some(action) = request.get("activate") {
        let name = action
            .as_str()
            .ok_or_else(|| "\"activate\" takes an action's name".to_owned())?;
        return Action::named(name).map(Action::command);
    }
    if let Some(share) = request.get("share") {
        let share = share
            .as_object()
            .ok_or_else(|| "\"share\" takes an object".to_owned())?;
        return share_fields(share)
            .check()
            .map(|request| UiCommand::Share(Box::new(request)));
    }
    if let Some(task) = request.get("open_task") {
        let task = task.as_str().unwrap_or_default();
        return task
            .parse()
            .map(UiCommand::OpenTask)
            .map_err(|_| format!("{task:?} isn't a Task id"));
    }
    Err("the request asks for nothing: give \"activate\", \"share\" or \"open_task\"".to_owned())
}

/// What a `share` request carries, before it is checked.
fn share_fields(share: &Map<String, Value>) -> ShareFields {
    let text = |key: &str| {
        share
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let list = |key: &str| {
        share
            .get(key)
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    ShareFields {
        files: list("files"),
        links: list("links"),
        text: text("text"),
        title: text("title"),
        task: share.get("task").map(|_| text("task")),
        new: share.get("new").and_then(Value::as_bool).unwrap_or(false),
    }
}

#[cfg(test)]
mod tests;
