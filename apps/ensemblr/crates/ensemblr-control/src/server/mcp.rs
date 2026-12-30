//! `POST /mcp` (phase 12's §3.3): stateless streamable HTTP, one JSON-RPC
//! message a request, the caller decided by its token. `initialize`,
//! `ping`, `tools/list` (the table's tools the policy lists for the
//! caller's audience, cached per audience), `tools/call`; notifications
//! are 202, and `notifications/cancelled` drops the call it names. A batch
//! is `-32600`.
//!
//! A blocking op answers as `text/event-stream` when the client accepts
//! it: a `notifications/progress` every heartbeat when the call carries a
//! `progressToken`, an SSE comment otherwise, then the response. That
//! keeps a fetch-based client's body timeout from firing during a long
//! wait. Dropping the stream drops the call.

use std::collections::HashMap;
use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use ensemblr_policy::Spelling;
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::{App, bad_request, json as json_answer, raw_json, run, status};
use crate::args;
use crate::audience::Audience;
use crate::describe;
use crate::envelope::Reply;
use crate::op::Op;
use crate::origin::{Origin, Token};
use crate::policy;
use crate::table::{Access, TOOLS};

/// The MCP versions the server speaks, oldest first; a client asking for
/// another gets the newest.
pub const PROTOCOL_VERSIONS: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", NEWEST];

/// The newest of [`PROTOCOL_VERSIONS`].
const NEWEST: &str = "2025-11-25";

/// JSON-RPC's codes.
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
/// The call was cancelled before it answered (`notifications/cancelled`).
const CANCELLED: i64 = -32800;

/// The tools `audience` is listed, each as MCP's `tools/list` and the Pi
/// extension's tools file give it: `name`, `description` (spelled for the
/// caller), `inputSchema` and `annotations.readOnlyHint`.
#[must_use]
pub fn tool_list(audience: &Audience, spelling: Spelling) -> Vec<Value> {
    TOOLS
        .iter()
        .filter_map(|def| Some((def, def.tool?)))
        .filter(|(def, _)| policy::listed(audience, def.op))
        .map(|(def, name)| {
            json!({
                "name": name,
                "description": describe::description(def.op, spelling),
                "inputSchema": args::schema(def.op),
                "annotations": {"readOnlyHint": def.gate.access == Access::Read},
            })
        })
        .collect()
}

/// `tools/list`'s answers, serialized once per audience and spelling.
#[derive(Default)]
pub(super) struct Tools {
    cached: Mutex<HashMap<(Audience, Spelling), Arc<str>>>,
}

impl Tools {
    fn get(&self, audience: Audience, spelling: Spelling) -> Arc<str> {
        let mut cached = self.cached.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(cached.entry((audience, spelling)).or_insert_with(|| {
            Value::Array(tool_list(&audience, spelling))
                .to_string()
                .into()
        }))
    }
}

/// The calls in flight by token and JSON-RPC id, for
/// `notifications/cancelled`.
#[derive(Default)]
pub(super) struct Inflight {
    calls: Mutex<HashMap<(Token, String), oneshot::Sender<()>>>,
}

impl Inflight {
    /// Registers a call; it is cancelled when the receiver fires.
    fn register(self: &Arc<Self>, key: (Token, String)) -> (oneshot::Receiver<()>, Registered) {
        let (cancel, cancelled) = oneshot::channel();
        self.lock().insert(key.clone(), cancel);
        let registered = Registered {
            inflight: Arc::clone(self),
            key,
        };
        (cancelled, registered)
    }

    /// Cancels `token`'s call `id`, if it is in flight.
    fn cancel(&self, key: &(Token, String)) {
        if let Some(cancel) = self.lock().remove(key) {
            // The call may have answered already; then there's nothing to drop.
            let _answered = cancel.send(());
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<(Token, String), oneshot::Sender<()>>> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A call's place in [`Inflight`], given up when the call ends.
struct Registered {
    inflight: Arc<Inflight>,
    key: (Token, String),
}

impl Drop for Registered {
    fn drop(&mut self) {
        self.inflight.lock().remove(&self.key);
    }
}

/// Answers one JSON-RPC message from `origin`.
pub(super) async fn answer(
    app: &Arc<App>,
    origin: Arc<Origin>,
    token: Token,
    headers: &HeaderMap,
    body: &[u8],
) -> Response {
    let read = Instant::now();
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return bad_request("The body must be one JSON-RPC message.");
    };
    let Value::Object(message) = message else {
        let error = if message.is_array() {
            "Batches aren't supported: send one message a request."
        } else {
            "A JSON-RPC message is an object."
        };
        return reply(&rpc_error(&Value::Null, INVALID_REQUEST, error));
    };
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // A response to something the server never asked: nothing to do.
        return status(StatusCode::ACCEPTED);
    };
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let id = message.get("id").cloned();
    if method.starts_with("notifications/") || id.is_none() {
        if method == "notifications/cancelled" {
            cancelled(app, token, &params);
        }
        return status(StatusCode::ACCEPTED);
    }
    let id = id.unwrap_or(Value::Null);
    match method {
        "initialize" => reply(&result(&id, &initialize(app, &origin, &params))),
        "ping" => reply(&result(&id, &json!({}))),
        "tools/list" => {
            let audience = app.dispatch.audience(&origin);
            let tools = app.tools.get(audience, origin.spelling);
            raw_json(
                StatusCode::OK,
                format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"tools":{tools}}}}}"#),
            )
        }
        "tools/call" => call(app, origin, token, headers, id, &params, read).await,
        _ => reply(&rpc_error(
            &id,
            METHOD_NOT_FOUND,
            &format!("The server has no method `{method}`."),
        )),
    }
}

/// `initialize`: the version both speak, the tools capability, and the
/// caller's playbook as `instructions`.
fn initialize(app: &App, origin: &Origin, params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|known| Some(*known) == asked)
        .unwrap_or(NEWEST);
    let mut answer = json!({
        "protocolVersion": version,
        "capabilities": {"tools": {"listChanged": false}},
        "serverInfo": {"name": "ensemblr", "version": env!("CARGO_PKG_VERSION")},
    });
    let audience = app.dispatch.audience(origin);
    let instructions = describe::instructions(&audience, origin.spelling);
    if let Some(fields) = answer.as_object_mut()
        && !instructions.is_empty()
    {
        fields.insert("instructions".to_owned(), Value::String(instructions));
    }
    answer
}

/// `notifications/cancelled`: drops the call it names, if it runs.
fn cancelled(app: &App, token: Token, params: &Value) {
    if let Some(id) = params.get("requestId") {
        app.inflight.cancel(&(token, id.to_string()));
    }
}

/// `tools/call`: the tool's op, its arguments parsed, then the call; a
/// blocking op streams when the client accepts it. `app` dispatches for
/// `origin` and `token`; `headers` select streaming, `id` identifies the RPC,
/// `params` hold its raw input, and `read` starts its timing. Returns the HTTP response.
async fn call(
    app: &Arc<App>,
    origin: Arc<Origin>,
    token: Token,
    headers: &HeaderMap,
    id: Value,
    params: &Value,
    read: Instant,
) -> Response {
    let named = params.get("name").and_then(Value::as_str);
    let Some(op) = named.and_then(Op::from_tool) else {
        let name = named.unwrap_or_default();
        return reply(&rpc_error(
            &id,
            INVALID_PARAMS,
            &format!("No tool `{name}`: read tools/list for the ones you have."),
        ));
    };
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
    let progress = params
        .get("_meta")
        .and_then(|meta| meta.get("progressToken"))
        .cloned();
    let (mut cancel, registered) = app.inflight.register((token, id.to_string()));
    let running = Arc::clone(app);
    let outcome = async move {
        let _registered = registered;
        let reply = async {
            let parsed = policy::withheld(&running.dispatch.audience(&origin), op, origin.spelling)
                .and_then(|()| args::parse(op, arguments.clone()));
            match parsed {
                Ok(parsed) => run(&running, origin, parsed, arguments).await,
                Err(refused) => Err(refused),
            }
        };
        tokio::select! {
            reply = reply => Some(reply),
            Ok(()) = &mut cancel => None,
        }
    };
    if op.def().blocking && streams(headers) {
        return stream(Arc::clone(app), op, id, progress, Box::pin(outcome), read);
    }
    let answered = outcome.await;
    let response = reply(&finished(&id, answered.as_ref()));
    app.stats.answered(op, read.elapsed());
    response
}

/// Whether the client takes an SSE answer.
fn streams(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::ACCEPT)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|accept| accept.contains("text/event-stream"))
}

/// A call that may still be running: its reply, or `None` once cancelled.
type Outcome = Pin<Box<dyn Future<Output = Option<Reply>> + Send>>;

/// The SSE answer of a blocking call: a beat every heartbeat until the
/// call answers, then its response.
fn stream(
    app: Arc<App>,
    op: Op,
    id: Value,
    progress: Option<Value>,
    outcome: Outcome,
    read: Instant,
) -> Response {
    struct Beat {
        app: Arc<App>,
        id: Value,
        progress: Option<Value>,
        outcome: Option<Outcome>,
        beats: u64,
    }
    let stop = app.stop.clone();
    let start = Beat {
        app,
        id,
        progress,
        outcome: Some(outcome),
        beats: 0,
    };
    let events = futures_util::stream::unfold(start, move |mut beat| async move {
        let mut outcome = beat.outcome.take()?;
        let heartbeat = beat.app.config.heartbeat;
        tokio::select! {
            answered = &mut outcome => {
                let message = finished(&beat.id, answered.as_ref());
                beat.app.stats.answered(op, read.elapsed());
                Some((Ok::<_, Infallible>(event(&message)), beat))
            }
            () = tokio::time::sleep(heartbeat) => {
                beat.beats += 1;
                let sent = beat.progress.as_ref().map_or_else(
                    || Bytes::from_static(b": keepalive\n\n"),
                    |token| event(&json!({
                        "jsonrpc": "2.0",
                        "method": "notifications/progress",
                        "params": {"progressToken": token, "progress": beat.beats},
                    })),
                );
                beat.outcome = Some(outcome);
                Some((Ok(sent), beat))
            }
        }
    });
    let events = events.take_until(super::stopped(stop));
    let mut response = Response::new(Body::from_stream(events));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
}

/// One SSE event carrying `message`.
fn event(message: &Value) -> Bytes {
    Bytes::from(format!("event: message\ndata: {message}\n\n"))
}

/// The response to a call: MCP's tool result (a refusal is a tool error,
/// so the model reads why), or the cancellation.
fn finished(id: &Value, answered: Option<&Reply>) -> Value {
    match answered {
        Some(Ok(value)) => result(
            id,
            &json!({"content": [{"type": "text", "text": value.to_string()}], "isError": false}),
        ),
        Some(Err(refused)) => result(
            id,
            &json!({
                "content": [{"type": "text", "text": refused.to_json().to_string()}],
                "isError": true,
            }),
        ),
        None => rpc_error(id, CANCELLED, "The call was cancelled."),
    }
}

fn result(id: &Value, result: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn rpc_error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn reply(message: &Value) -> Response {
    json_answer(StatusCode::OK, message)
}
