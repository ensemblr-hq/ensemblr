//! The single instance over a Unix socket, as macOS runs it (ADR 0063):
//! `ensemblr-desktop`'s `single_instance` (Ensemblr ADR 0105), in the
//! app's data directory, with Concierge's requests over it.
//!
//! The owner holds an exclusive lock on `app.lock` and listens on
//! `app.sock` beside it, which only the user may reach; a socket a crashed
//! app left behind is replaced, never trusted. A second launch that finds
//! the lock taken connects, writes one request as a line of JSON and reads
//! one line back: `ok`, or why the owner refused. A request is one of:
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
//! The owner checks all of it again, and gives a request two seconds and
//! 1 MiB, so a client that stalls or floods it is cut off. It is plain
//! Unix, so its tests run on Linux too; only macOS uses it.

use std::path::Path;
use std::time::Duration;

pub(crate) use ensemblr_desktop::single_instance::Listening;
use ensemblr_desktop::single_instance::{self, Claim as Shared};
use serde_json::{Map, Value, json};
use tokio::sync::mpsc::{self, UnboundedSender};

use super::{Action, Claim, Forward, ShareFields};
use crate::command::{Received, Source, UiCommand};

// What the tests beside this file reach through it.
#[cfg(test)]
use ensemblr_desktop::single_instance::{LOCK, MAX_LINE_BYTES, READ_PATIENCE, SOCKET};
#[cfg(test)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(test)]
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

/// How long a second launch waits for the owner to answer.
pub(super) const FORWARD_PATIENCE: Duration = Duration::from_secs(5);

/// Takes the single instance in `directory`, or hands `forward` to whoever
/// has it, waiting up to `patience` for an answer. Run it on the tokio
/// runtime.
pub(super) async fn claim_in(
    directory: &Path,
    forward: Option<Forward>,
    patience: Duration,
) -> Claim<Listening> {
    let (sender, commands) = mpsc::unbounded_channel();
    let line = forward.as_ref().map(request_line);
    let accept = move |line: String| receive(&line, &sender);
    match single_instance::claim(directory, line.as_deref(), patience, accept).await {
        Shared::Owner(connection) => Claim::Owner {
            connection,
            commands,
        },
        Shared::Forwarded => Claim::Forwarded,
        Shared::Refused(reason) => Claim::Refused(reason),
        Shared::Alone(reason) => Claim::Alone(reason),
    }
}

/// Hands the command `line` asks for to the UI.
fn receive(line: &str, commands: &UnboundedSender<Received>) -> Result<(), String> {
    let command = command_from_line(line)?;
    // A Share's text, links and paths are the user's: only how many.
    match &command {
        UiCommand::Share(request) => tracing::debug!(
            files = request.share.files().len(),
            links = request.share.links().len(),
            text = request.share.text().len(),
            "asked to share over the app's socket"
        ),
        other => tracing::debug!(command = ?other, "asked over the app's socket"),
    }
    commands
        .send(Received::now(command, Source::SecondLaunch))
        .map_err(|_closed| "Concierge is quitting.".to_owned())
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
