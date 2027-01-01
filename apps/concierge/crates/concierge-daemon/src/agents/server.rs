//! The tools' MCP server: JSON-RPC over HTTP on `127.0.0.1`, one answer per
//! request (MCP's streamable HTTP, without a stream).
//!
//! A request needs the token of a running launch. One with an `Origin`, or a
//! `Host` other than this server's, is refused first, so no web page reaches
//! it, even through DNS rebinding.

use std::net::TcpListener;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use serde_json::{Map, Value, json};
use tokio::sync::{oneshot, watch};
use tokio::time::{Instant, sleep, timeout};

use super::tools::{self, Unreadable};
use super::{Answer, Ask, Call, Hub, SERVER_NAME};
use crate::task::AgentLine;

/// The protocol versions the server speaks, oldest first.
const PROTOCOL_VERSIONS: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", NEWEST_VERSION];

/// The newest version it speaks, which it answers any other with.
const NEWEST_VERSION: &str = "2025-11-25";

/// The largest request it reads, in bytes: a brief can carry a document.
const MAX_BODY: usize = 1024 * 1024;

/// How long a call may take to show in the Harness's events before the
/// oldest one of its tool is taken for it, and as long again before it is
/// refused.
const SEEN_WITHIN: Duration = Duration::from_secs(3);

/// How long between two looks for a call that doesn't show yet.
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// How long one call waits for agents before it says that they still work.
/// Some Harnesses' HTTP clients give up after five minutes without an answer.
const WAIT_LAP: Duration = Duration::from_mins(4);

/// JSON-RPC's code for a message that isn't JSON.
const PARSE_ERROR: i64 = -32700;

/// JSON-RPC's code for a message that is no request.
const INVALID_REQUEST: i64 = -32600;

/// JSON-RPC's code for a method the server doesn't have.
const METHOD_NOT_FOUND: i64 = -32601;

/// JSON-RPC's code for parameters that don't fit the method.
const INVALID_PARAMS: i64 = -32602;

/// Serves `hub`'s tools on `listener` until `stopping` says so. A call still
/// waiting then ends with the process.
pub(super) async fn serve(
    listener: TcpListener,
    hub: Arc<Hub>,
    mut stopping: watch::Receiver<bool>,
) {
    let listener = match tokio::net::TcpListener::from_std(listener) {
        Ok(listener) => listener,
        Err(error) => {
            tracing::error!(%error, "couldn't serve the agents' tools");
            return;
        }
    };
    let app = Router::new()
        .route("/mcp", post(answer))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(hub);
    tokio::select! {
        served = axum::serve(listener, app) => {
            if let Err(error) = served {
                tracing::error!(%error, "the agents' tools stopped being served");
            }
        }
        _ = stopping.wait_for(|stopping| *stopping) => {}
    }
}

/// Answers one request, `body` with its `headers`, from `hub`.
async fn answer(State(hub): State<Arc<Hub>>, headers: HeaderMap, body: Bytes) -> Response {
    if !comes_from_a_program(&headers, hub.port.get().copied()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(line) = token(&headers).and_then(|token| hub.line(token)) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    match reply(&line, &body).await {
        Some(reply) => (
            [(header::CONTENT_TYPE, "application/json")],
            reply.to_string(),
        )
            .into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

/// Whether a request with `headers` was made by a program on this computer
/// for the server on `port`, rather than by a web page.
fn comes_from_a_program(headers: &HeaderMap, port: Option<u16>) -> bool {
    let host = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok());
    let ours = port.is_some_and(|port| {
        host == Some(&format!("127.0.0.1:{port}")) || host == Some(&format!("localhost:{port}"))
    });
    ours && !headers.contains_key(header::ORIGIN)
}

/// The bearer token in `headers`, if there is one.
fn token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

/// The JSON-RPC answer to the message `body` from the launch behind `line`,
/// or `None` for a notification, which gets none.
async fn reply(line: &OnceLock<AgentLine>, body: &[u8]) -> Option<Value> {
    let message: Map<String, Value> = match serde_json::from_slice(body) {
        Ok(Value::Object(message)) => message,
        Ok(_) => {
            let problem = "A message must be one JSON-RPC object.";
            return Some(failure(&Value::Null, INVALID_REQUEST, problem));
        }
        Err(error) => {
            let problem = format!("That isn't JSON: {error}");
            return Some(failure(&Value::Null, PARSE_ERROR, &problem));
        }
    };
    let id = message.get("id")?;
    let method = message.get("method").and_then(Value::as_str)?;
    let params = message.get("params").unwrap_or(&Value::Null);
    let answer = match method {
        "initialize" => Ok(initialize(params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::definitions()})),
        "tools/call" => called(line, params).await,
        other => Err((METHOD_NOT_FOUND, format!("There's no method {other:?}."))),
    };
    Some(match answer {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, problem)) => failure(id, code, &problem),
    })
}

/// The answer to `initialize` with `params`.
fn initialize(params: &Value) -> Value {
    let version = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .filter(|requested| PROTOCOL_VERSIONS.contains(requested))
        .unwrap_or(NEWEST_VERSION);
    json!({
        "protocolVersion": version,
        "capabilities": {"tools": {}},
        "serverInfo": {"name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION")},
        "instructions": tools::INSTRUCTIONS,
    })
}

/// The result of the tool call `params` describe, made by the launch behind
/// `line`.
///
/// # Errors
///
/// A JSON-RPC code and message for a call of no tool of the server's. One the
/// tool turns down is a result the agent reads.
async fn called(line: &OnceLock<AgentLine>, params: &Value) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| (INVALID_PARAMS, "tools/call needs a tool name.".to_owned()))?;
    let arguments = params.get("arguments").unwrap_or(&Value::Null);
    let ask = match tools::parse(name, arguments) {
        Ok(ask) => ask,
        Err(Unreadable::Tool) => {
            return Err((INVALID_PARAMS, format!("There's no tool {name:?}.")));
        }
        Err(Unreadable::Arguments(problem)) => return Ok(result(&problem, true)),
    };
    Ok(match asked(line, ask, arguments).await {
        Ok(said) => result(&said, false),
        Err(refused) => result(&refused, true),
    })
}

/// Has the Task behind `line` answer `ask`, which came with `arguments`. A
/// call its events don't show yet is asked again until they do: the Harness
/// writes a call down before it makes it, so that takes a moment at most.
///
/// # Errors
///
/// Why the tool did nothing, for the agent to read.
async fn asked(line: &OnceLock<AgentLine>, ask: Ask, arguments: &Value) -> Result<String, String> {
    const GONE: &str = "This Task is stopping.";
    let line = line.get().ok_or(GONE)?;
    let waits = matches!(ask, Ask::Wait { .. });
    let began = Instant::now();
    loop {
        let call = Call {
            ask: ask.clone(),
            arguments: arguments.clone(),
            exact: began.elapsed() < SEEN_WITHIN,
        };
        let answer = line.ask(call).ok_or(GONE)?;
        match answered(answer, waits).await.ok_or(GONE)? {
            Answer::Said(said) => return Ok(said),
            Answer::Refused(why) => return Err(why),
            Answer::Unseen if began.elapsed() < SEEN_WITHIN * 2 => sleep(LOOK_AGAIN).await,
            Answer::Unseen => {
                return Err(
                    "Concierge couldn't tell which call this is, so nothing was \
                            started. Call the tool again."
                        .to_owned(),
                );
            }
        }
    }
}

/// What the actor sends on `answer`, or `None` once the Task is gone. A call
/// that `waits` for agents longer than [`WAIT_LAP`] is told that they still
/// work, and dropping it tells the actor that nobody listens any more.
async fn answered(answer: oneshot::Receiver<Answer>, waits: bool) -> Option<Answer> {
    if !waits {
        return answer.await.ok();
    }
    timeout(WAIT_LAP, answer).await.map_or_else(
        |_elapsed| {
            Some(Answer::Said(
                "None of them has ended yet. Call wait_for_agents again to keep waiting, or go \
                 on: an answer that comes later reaches you in a message."
                    .to_owned(),
            ))
        },
        Result::ok,
    )
}

/// A tool's result saying `text`, as an error when it `failed`.
fn result(text: &str, failed: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": failed})
}

/// The JSON-RPC error `code` with `message` for the request `id`.
fn failure(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, OnceLock};

    use axum::http::{HeaderMap, HeaderValue, header};
    use concierge_protocol::AgentSettings;
    use serde_json::{Value, json};
    use tokio::sync::watch;

    use super::{comes_from_a_program, reply, token};
    use crate::agents::{Hub, spawn};

    /// What a launch whose actor doesn't run yet is answered for `message`.
    async fn ask(message: Value) -> Option<Value> {
        reply(&OnceLock::new(), message.to_string().as_bytes()).await
    }

    #[tokio::test]
    async fn a_harness_can_initialize_and_list_the_tools_before_its_task_runs() {
        let initialized = ask(json!({
            "jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": {"protocolVersion": "2025-06-18", "capabilities": {}},
        }))
        .await
        .unwrap();
        assert_eq!(initialized["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(
            initialized["result"]["serverInfo"]["name"],
            "concierge-agents"
        );
        let notification = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert_eq!(ask(notification).await, None);

        let listed = ask(json!({"jsonrpc": "2.0", "id": "l", "method": "tools/list"}))
            .await
            .unwrap();
        let names: Vec<&str> = listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "list_harnesses",
                "start_agent",
                "send_to_agent",
                "wait_for_agents",
                "stop_agent"
            ]
        );
    }

    #[tokio::test]
    async fn a_call_that_cant_be_read_is_an_error_the_agent_reads() {
        let call = |name: &str, arguments: Value| {
            json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": {"name": name, "arguments": arguments},
            })
        };

        let empty = ask(call("start_agent", json!({}))).await.unwrap();
        assert_eq!(empty["result"]["isError"], true);
        let unknown = ask(call("format_disk", json!({}))).await.unwrap();
        assert_eq!(unknown["error"]["code"], -32602);
        let early = ask(call("list_harnesses", json!({}))).await.unwrap();
        assert_eq!(
            early["result"]["content"][0]["text"],
            "This Task is stopping."
        );
        assert_eq!(
            ask(json!({"jsonrpc": "2.0", "id": 2, "method": "resources/list"}))
                .await
                .unwrap()["error"]["code"],
            -32601
        );
        assert_eq!(ask(json!([])).await.unwrap()["error"]["code"], -32600);
    }

    #[test]
    fn a_web_page_is_turned_away() {
        let headers = |host: &str, origin: Option<&str>| {
            let mut headers = HeaderMap::new();
            headers.insert(header::HOST, HeaderValue::from_str(host).unwrap());
            if let Some(origin) = origin {
                headers.insert(header::ORIGIN, HeaderValue::from_str(origin).unwrap());
            }
            headers
        };

        assert!(comes_from_a_program(
            &headers("127.0.0.1:4100", None),
            Some(4100)
        ));
        for (host, origin) in [
            ("evil.example:4100", None),
            ("127.0.0.1:4101", None),
            ("127.0.0.1:4100", Some("https://evil.example")),
        ] {
            assert!(
                !comes_from_a_program(&headers(host, origin), Some(4100)),
                "{host}"
            );
        }
    }

    #[test]
    fn only_a_bearer_token_counts() {
        let mut headers = HeaderMap::new();
        assert_eq!(token(&headers), None);
        headers.insert(header::AUTHORIZATION, HeaderValue::from_static("Basic abc"));
        assert_eq!(token(&headers), None);
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer abc"),
        );
        assert_eq!(token(&headers), Some("abc"));
    }

    #[tokio::test]
    async fn the_server_answers_a_known_token_alone_and_ends_with_the_daemon() {
        let hub = Arc::new(Hub::new(AgentSettings::default()));
        let listener = hub.listen();
        let (stop, stopping) = watch::channel(false);
        let serving = spawn(&hub, listener, stopping).unwrap();
        let registration = hub.register().unwrap();
        let url = format!("http://127.0.0.1:{}/mcp", registration.port);
        let ping = |token: String| {
            let url = url.clone();
            tokio::task::spawn_blocking(move || {
                ureq::post(&url)
                    .header("Authorization", &format!("Bearer {token}"))
                    .send(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#)
                    .map(|response| response.status().as_u16())
                    .map_err(|error| error.to_string())
            })
        };

        assert_eq!(ping(registration.token.clone()).await.unwrap(), Ok(200));
        assert!(
            ping("someone-else".to_owned())
                .await
                .unwrap()
                .unwrap_err()
                .contains("401")
        );
        stop.send(true).unwrap();
        serving.await.unwrap();
    }
}
