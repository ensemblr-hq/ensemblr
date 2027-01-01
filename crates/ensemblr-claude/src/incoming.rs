//! What a `claude` process writes on stdout, sorted into typed values.
//!
//! Shapes checked against Claude Code 2.1.292 (the recordings in
//! `tests/fixtures/`) and the TypeScript Agent SDK 0.3.293, which was built
//! against 2.1.293. The types themselves, [`Event`] and the messages it
//! carries, live in `ensemblr-harness`: every Harness's events are those.
//!
//! The protocol drifts between CLI releases, so nothing here fails on
//! something new. A message type this crate doesn't know, or a known one in
//! a shape it doesn't expect, arrives as [`Event::Unknown`] with its JSON
//! intact.

mod activity;
pub(crate) mod diagnostics;

use ensemblr_harness::{
    AssistantMessage, Background, CommandOutput, ContentBlock, Event, Init, RateLimit,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::control::{self, ControlRequest, ControlResponse};

/// Where an assistant message names the local slash command it answers.
const LOCAL_COMMAND_RUN: &str = "local_command_run";

/// A line from stdout, sorted by who handles it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Incoming {
    /// For whoever drives the session. Boxed: an event is many times the
    /// size of the other variants.
    Event(Box<Event>),
    /// The answer to a control request the session sent.
    ControlResponse(ControlResponse),
    /// A control request the session doesn't support and answers with an
    /// error.
    ControlRequest(ControlRequest),
}

impl Incoming {
    /// `event`, for whoever drives the session.
    pub(crate) fn event(event: Event) -> Self {
        Self::Event(Box::new(event))
    }
}

/// A line of stdout that isn't a JSON object.
#[derive(Debug, thiserror::Error)]
#[error("claude wrote a line that isn't a JSON object")]
pub(crate) struct NotJson(#[source] Option<serde_json::Error>);

pub(crate) use activity::Runs;

/// Sorts a recorded line without Session state.
#[cfg(test)]
pub(crate) fn parse_line(line: &str) -> Result<Incoming, NotJson> {
    read_object(line).map(message)
}

/// Parses a stdout line with what the Session's `runs` know of its tasks.
/// Returns `None` for a stale task frame.
///
/// # Errors
///
/// [`NotJson`] when `line` isn't a JSON object.
pub(crate) fn parse_current(line: &str, runs: &mut Runs) -> Result<Option<Incoming>, NotJson> {
    let object = read_object(line)?;
    if !runs.observe(&object) {
        return Ok(None);
    }
    let mut incoming = message(object);
    runs.reduce(&mut incoming);
    Ok(Some(incoming))
}

/// Reads the JSON object that represents a single stdout frame.
fn read_object(line: &str) -> Result<Map<String, Value>, NotJson> {
    let value: Value = serde_json::from_str(line).map_err(|error| NotJson(Some(error)))?;
    match value {
        Value::Object(object) => Ok(object),
        _ => Err(NotJson(None)),
    }
}

/// Sorts a stdout object into an event or a control frame.
fn message(object: Map<String, Value>) -> Incoming {
    match object.get("type").and_then(Value::as_str) {
        Some("system") => system(object),
        Some("active_goal") => activity::goal(object),
        Some("assistant") if object.get(LOCAL_COMMAND_RUN).is_some_and(Value::is_object) => {
            typed_event(object, command_output_event, None)
        }
        Some("assistant") => typed_event(object, Event::Assistant, None),
        Some("user") => typed_event(object, Event::User, None),
        Some("stream_event") => typed_event(object, Event::Partial, None),
        Some("result") => typed_event(object, Event::Result, None),
        Some("rate_limit_event") => rate_limit(object),
        Some("control_request") => control::parse_request(Value::Object(object)),
        Some("control_response") => control::parse_response(Value::Object(object)),
        Some("control_cancel_request") => control::parse_cancel(Value::Object(object)),
        _ => Incoming::event(Event::Unknown(Value::Object(object))),
    }
}

/// Routes a system frame by subtype, keeping unrecognized subtypes as system events.
fn system(mut object: Map<String, Value>) -> Incoming {
    match object.get("subtype").and_then(Value::as_str) {
        Some("init") => {
            let subtype = object.remove("subtype");
            typed_event::<Init>(object, Event::Init, subtype)
        }
        Some("local_command_output") => local_command_output(object),
        Some("task_started") => background(object, Background::Started),
        Some("task_notification") => background(object, Background::Ended),
        Some("task_progress") => activity::progress(object),
        Some("task_updated") => activity::updated(object),
        Some("background_tasks_changed") => activity::snapshot(object),
        _ => typed_event(object, Event::System, None),
    }
}

/// A `task_started` or `task_notification` system message as
/// [`Event::Background`], or as any other system message when it lacks
/// what one needs, such as the tool call that started the work.
fn background<T: DeserializeOwned>(
    object: Map<String, Value>,
    wrap: fn(T) -> Background,
) -> Incoming {
    let mut fields = object.clone();
    // They name the message; neither is a field of the payload.
    fields.remove("type");
    fields.remove("subtype");
    match T::deserialize(&Value::Object(fields)) {
        Ok(typed) => Incoming::event(Event::Background(wrap(typed))),
        Err(_) => typed_event(object, Event::System, None),
    }
}

/// The output carried by `message`, an assistant message Claude Code wrote
/// for a local slash command.
fn command_output_event(message: AssistantMessage) -> Event {
    let command = message
        .extra
        .get(LOCAL_COMMAND_RUN)
        .and_then(|run| run.get("command"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let text = message
        .message
        .content
        .into_iter()
        .filter_map(|block| match block {
            ContentBlock::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    Event::CommandOutput(CommandOutput { command, text })
}

/// A `local_command_output` system message as [`Event::CommandOutput`], or
/// as any other system message if it carries no text.
fn local_command_output(object: Map<String, Value>) -> Incoming {
    if let Some(text) = object.get("content").and_then(Value::as_str) {
        return Incoming::event(Event::CommandOutput(CommandOutput {
            command: None,
            text: text.to_owned(),
        }));
    }
    tracing::warn!("claude sent a local command's output without its text");
    typed_event(object, Event::System, None)
}

/// A `rate_limit_event` as [`Event::RateLimit`], from its
/// `rate_limit_info`: `resetsAt` is in seconds, the event in milliseconds.
/// What it doesn't read stays in `extra`; one without a status stays raw.
fn rate_limit(object: Map<String, Value>) -> Incoming {
    let info = object.get("rate_limit_info").and_then(Value::as_object);
    let Some(status) = info
        .and_then(|info| info.get("status"))
        .and_then(Value::as_str)
    else {
        return Incoming::event(Event::Unknown(Value::Object(object)));
    };
    let mut extra = info.cloned().unwrap_or_default();
    let mut take = |key: &str| extra.remove(key);
    let status = status.to_owned();
    take("status");
    let resets_at = take("resetsAt")
        .and_then(|at| at.as_i64())
        .and_then(|seconds| seconds.checked_mul(1000));
    let window = take("rateLimitType").and_then(|window| window.as_str().map(str::to_owned));
    let utilization = take("utilization").and_then(|used| used.as_f64());
    Incoming::event(Event::RateLimit(RateLimit {
        status,
        resets_at,
        window,
        utilization,
        extra,
    }))
}

/// Reads `object` as `T`, or keeps it raw if it doesn't fit. `restore` is a
/// field the caller took out before reading, put back for the raw copy.
fn typed_event<T: DeserializeOwned>(
    mut object: Map<String, Value>,
    wrap: fn(T) -> Event,
    restore: Option<Value>,
) -> Incoming {
    // `type` names the variant; it isn't a field of the payload.
    let kind = object.remove("type");
    let value = Value::Object(object);
    Incoming::event(match T::deserialize(&value) {
        Ok(typed) => wrap(typed),
        Err(error) => {
            tracing::warn!(%error, "claude sent a message in an unexpected shape; keeping it raw");
            let mut raw = value;
            if let Some(map) = raw.as_object_mut() {
                map.extend(kind.map(|kind| ("type".to_owned(), kind)));
                map.extend(restore.map(|subtype| ("subtype".to_owned(), subtype)));
            }
            Event::Unknown(raw)
        }
    })
}

#[cfg(test)]
mod activity_tests;
#[cfg(test)]
mod context_window_tests;
#[cfg(test)]
mod tests;
