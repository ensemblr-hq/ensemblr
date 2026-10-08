//! A hand-written MCP server: JSON-RPC 2.0 over stdio, one message per
//! line.
//!
//! It answers `initialize`, `ping`, `tools/list` and `tools/call`, and
//! takes notifications without answering. Requests are handled one at a
//! time, in the order they arrive, so tool calls never overlap.

use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufRead, AsyncWrite, AsyncWriteExt};

use crate::backend::BoxFuture;
use crate::tool::{self, CallError, ToolCall, ToolFailure, ToolOutput};
use crate::wire::{self, WireError};

/// The protocol versions this server speaks, oldest first. It answers an
/// `initialize` with the client's version when it is one of these, and the
/// newest otherwise.
const PROTOCOL_VERSIONS: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", NEWEST_VERSION];

/// The newest protocol version this server speaks.
const NEWEST_VERSION: &str = "2025-11-25";

/// The longest line the server reads from Claude Code. A tool call is
/// small; the longest is a `type_text` of [`tool::MAX_TEXT`] characters.
const MAX_REQUEST: usize = 1024 * 1024;

/// What the server tells Claude Code about its tools.
const INSTRUCTIONS: &str = "These tools see and drive the user's screen. Take a screenshot \
    first: every coordinate is in the pixels of the latest screenshot. The user watches an \
    overlay the whole time and can stop you with a hotkey.";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// Carries out tool calls whose arguments the server has checked.
pub trait ToolHandler: Send {
    /// Carries out `call`.
    fn call(&mut self, call: ToolCall) -> BoxFuture<'_, Result<ToolOutput, ToolFailure>>;
}

/// An MCP server that hands tool calls to `H`.
#[derive(Debug)]
pub struct McpServer<H> {
    handler: H,
}

impl<H: ToolHandler> McpServer<H> {
    /// A server whose tool calls go to `handler`.
    pub const fn new(handler: H) -> Self {
        Self { handler }
    }

    /// Serves requests from `input` and writes answers to `output` until
    /// `input` ends.
    ///
    /// # Errors
    ///
    /// A [`WireError`] when either side fails or a line is too long to be
    /// a request.
    pub async fn serve<R, W>(mut self, mut input: R, mut output: W) -> Result<(), WireError>
    where
        R: AsyncBufRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        while let Some(line) = wire::read_line(&mut input, MAX_REQUEST).await? {
            if let Some(answer) = self.handle_line(&line).await {
                output.write_all(answer.as_bytes()).await?;
                output.write_all(b"\n").await?;
                output.flush().await?;
            }
        }
        Ok(())
    }

    /// The answer to one line, or `None` for a notification or a blank
    /// line.
    pub async fn handle_line(&mut self, line: &str) -> Option<String> {
        if line.trim().is_empty() {
            return None;
        }
        let message: Value = match serde_json::from_str(line) {
            Ok(message) => message,
            Err(error) => {
                return Some(failure(
                    &Value::Null,
                    PARSE_ERROR,
                    &format!("That isn't JSON: {error}"),
                ));
            }
        };
        let Value::Object(message) = message else {
            return Some(failure(
                &Value::Null,
                INVALID_REQUEST,
                "A message must be one JSON-RPC object.",
            ));
        };
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str);
        let (Some(id), Some(method)) = (id, method) else {
            // A notification, or a response to a request this server never
            // sends: neither gets an answer.
            return None;
        };
        if !matches!(id, Value::String(_) | Value::Number(_)) {
            return Some(failure(
                &Value::Null,
                INVALID_REQUEST,
                "A request's id must be a string or a number.",
            ));
        }
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let answer = match method {
            "initialize" => Ok(initialize(&params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tool::definitions()})),
            "tools/call" => self.call(params).await,
            other => Err((METHOD_NOT_FOUND, format!("There's no method {other:?}."))),
        };
        Some(match answer {
            Ok(result) => success(&id, result),
            Err((code, message)) => failure(&id, code, &message),
        })
    }

    async fn call(&mut self, params: Value) -> Result<Value, (i64, String)> {
        let Value::Object(mut params) = params else {
            return Err((
                INVALID_PARAMS,
                "tools/call needs a name and arguments.".to_owned(),
            ));
        };
        let Some(Value::String(name)) = params.remove("name") else {
            return Err((INVALID_PARAMS, "tools/call needs a tool name.".to_owned()));
        };
        let arguments = params.remove("arguments").unwrap_or(Value::Null);
        let call = match ToolCall::parse(&name, arguments) {
            Ok(call) => call,
            Err(error @ CallError::UnknownTool(_)) => {
                return Err((INVALID_PARAMS, error.to_string()));
            }
            // Claude reads a tool's error and can try again with arguments
            // that fit.
            Err(error @ CallError::InvalidArguments(_)) => {
                return Ok(tool_error(&error.to_string()));
            }
        };
        Ok(match self.handler.call(call).await {
            Ok(output) => tool_result(output),
            Err(failure) => tool_error(&failure.message),
        })
    }
}

/// The answer to `initialize`.
fn initialize(params: &Value) -> Value {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let version = requested
        .filter(|requested| PROTOCOL_VERSIONS.contains(requested))
        .unwrap_or(NEWEST_VERSION);
    json!({
        "protocolVersion": version,
        "capabilities": {"tools": {}},
        "serverInfo": {"name": crate::SERVER_NAME, "version": env!("CARGO_PKG_VERSION")},
        "instructions": INSTRUCTIONS,
    })
}

fn tool_result(output: ToolOutput) -> Value {
    let content = match output {
        ToolOutput::Text { text } => vec![json!({"type": "text", "text": text})],
        ToolOutput::Image {
            data,
            width,
            height,
        } => vec![
            json!({"type": "image", "data": data, "mimeType": "image/png"}),
            json!({
                "type": "text",
                "text": format!(
                    "Screenshot, {width}×{height} pixels. Coordinates for the other tools are \
                     in these pixels."
                ),
            }),
        ],
    };
    json!({"content": content, "isError": false})
}

fn tool_error(message: &str) -> Value {
    json!({"content": [{"type": "text", "text": message}], "isError": true})
}

fn success(id: &Value, result: Value) -> String {
    let mut answer = Map::new();
    answer.insert("jsonrpc".to_owned(), json!("2.0"));
    answer.insert("id".to_owned(), id.clone());
    answer.insert("result".to_owned(), result);
    Value::Object(answer).to_string()
}

fn failure(id: &Value, code: i64, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::McpServer;
    use crate::backend::{Backend, BoxFuture};
    use crate::driver::Driver;
    use crate::fake::{FakeBackend, FakeCall};
    use crate::mcp::ToolHandler;
    use crate::tool::{Button, ToolCall, ToolFailure, ToolOutput};

    async fn server(backend: &FakeBackend) -> McpServer<Driver> {
        McpServer::new(Driver::new(backend.start_session().await.unwrap()))
    }

    async fn ask(server: &mut McpServer<impl ToolHandler>, request: &Value) -> Value {
        let answer = server.handle_line(&request.to_string()).await.unwrap();
        serde_json::from_str(&answer).unwrap()
    }

    fn call(id: u64, name: &str, arguments: &Value) -> Value {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        })
    }

    #[tokio::test]
    async fn a_session_initializes_lists_the_tools_and_calls_each_one() {
        let backend = FakeBackend::new();
        let mut server = server(&backend).await;

        let initialized = ask(
            &mut server,
            &json!({
                "jsonrpc": "2.0", "id": 0, "method": "initialize",
                "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                           "clientInfo": {"name": "claude-code", "version": "2"}},
            }),
        )
        .await;
        assert_eq!(initialized["id"], 0);
        assert_eq!(initialized["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(
            initialized["result"]["serverInfo"]["name"],
            "concierge-computer-use"
        );
        assert!(initialized["result"]["capabilities"]["tools"].is_object());
        let notification = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert_eq!(server.handle_line(&notification.to_string()).await, None);

        let listed = ask(
            &mut server,
            &json!({"jsonrpc": "2.0", "id": "list", "method": "tools/list"}),
        )
        .await;
        let names: Vec<&str> = listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["screenshot", "pointer_move", "click", "type_text", "key"]
        );

        let shot = ask(&mut server, &call(1, "screenshot", &json!({}))).await;
        let content = &shot["result"]["content"];
        assert_eq!(content[0]["type"], "image");
        assert_eq!(content[0]["mimeType"], "image/png");
        assert!(
            content[0]["data"]
                .as_str()
                .unwrap()
                .starts_with("iVBORw0KGgo")
        );
        assert!(content[1]["text"].as_str().unwrap().contains("1280×800"));
        assert_eq!(shot["result"]["isError"], false);

        for (id, name, arguments, said) in [
            (
                2,
                "pointer_move",
                json!({"x": 10, "y": 20}),
                "Moved the pointer to (10, 20).",
            ),
            (
                3,
                "click",
                json!({"x": 1, "y": 2}),
                "Clicked the left button at (1, 2).",
            ),
            (4, "type_text", json!({"text": "hé"}), "Typed 2 characters."),
            (5, "key", json!({"chord": "Return"}), "Pressed Return."),
        ] {
            let answer = ask(&mut server, &call(id, name, &arguments)).await;
            assert_eq!(answer["id"], id);
            assert_eq!(answer["result"]["content"][0]["text"], said, "{name}");
            assert_eq!(answer["result"]["isError"], false, "{name}");
        }
        let calls = backend.calls();
        assert!(calls.contains(&FakeCall::PointerMove { x: 10, y: 20 }));
        assert!(calls.contains(&FakeCall::Button {
            button: Button::Left,
            pressed: true
        }));
        assert!(calls.contains(&FakeCall::Key {
            keysym: 0xe9,
            pressed: true
        }));
        assert!(calls.contains(&FakeCall::Key {
            keysym: 0xff0d,
            pressed: false
        }));
    }

    #[tokio::test]
    async fn a_ping_is_answered_and_an_unknown_version_gets_the_newest() {
        let mut server = server(&FakeBackend::new()).await;

        let pong = ask(
            &mut server,
            &json!({"jsonrpc": "2.0", "id": 7, "method": "ping"}),
        )
        .await;
        let initialized = ask(
            &mut server,
            &json!({"jsonrpc": "2.0", "id": 8, "method": "initialize",
                    "params": {"protocolVersion": "1999-01-01"}}),
        )
        .await;

        assert_eq!(pong, json!({"jsonrpc": "2.0", "id": 7, "result": {}}));
        assert_eq!(initialized["result"]["protocolVersion"], "2025-11-25");
    }

    #[tokio::test]
    async fn malformed_json_is_a_parse_error_and_the_server_carries_on() {
        let mut server = server(&FakeBackend::new()).await;

        let answer = server.handle_line("{not json").await.unwrap();
        let answer: Value = serde_json::from_str(&answer).unwrap();
        let batch = ask(
            &mut server,
            &json!([{"jsonrpc": "2.0", "id": 1, "method": "ping"}]),
        )
        .await;
        let pong = ask(
            &mut server,
            &json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}),
        )
        .await;

        assert_eq!(answer["error"]["code"], -32700);
        assert_eq!(answer["id"], Value::Null);
        assert_eq!(batch["error"]["code"], -32600);
        assert_eq!(pong["result"], json!({}));
        assert_eq!(server.handle_line("   ").await, None);
    }

    #[tokio::test]
    async fn an_unknown_method_or_tool_is_a_protocol_error() {
        let mut server = server(&FakeBackend::new()).await;

        let method = ask(
            &mut server,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "resources/list"}),
        )
        .await;
        let tool = ask(&mut server, &call(2, "scroll", &json!({}))).await;

        assert_eq!(method["error"]["code"], -32601);
        assert_eq!(tool["error"]["code"], -32602);
        assert!(
            tool["error"]["message"]
                .as_str()
                .unwrap()
                .contains("scroll")
        );
    }

    #[tokio::test]
    async fn bad_arguments_are_a_tool_error_claude_can_read_and_nothing_runs() {
        let backend = FakeBackend::new();
        let mut server = server(&backend).await;

        let answer = ask(
            &mut server,
            &call(1, "click", &json!({"x": "left", "y": 2})),
        )
        .await;

        assert_eq!(answer["result"]["isError"], true);
        assert!(
            answer["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("click")
        );
        assert_eq!(backend.calls(), [FakeCall::StartSession]);
    }

    #[tokio::test]
    async fn a_backend_error_is_a_tool_error() {
        let backend = FakeBackend::new();
        let mut server = server(&backend).await;
        backend.fail_calls("The portal went away.");

        let answer = ask(&mut server, &call(1, "screenshot", &json!({}))).await;

        assert_eq!(answer["result"]["isError"], true);
        assert_eq!(
            answer["result"]["content"][0]["text"],
            "The portal went away."
        );
    }

    /// A handler that has stopped, like a session the kill switch ended.
    struct Stopped;

    impl ToolHandler for Stopped {
        fn call(&mut self, _call: ToolCall) -> BoxFuture<'_, Result<ToolOutput, ToolFailure>> {
            Box::pin(async { Err(ToolFailure::new("Stopped by the kill switch.")) })
        }
    }

    #[tokio::test]
    async fn a_stopped_session_answers_every_call_with_why_it_stopped() {
        let backend = FakeBackend::new();
        let mut driver = Driver::new(backend.start_session().await.unwrap());
        driver.stop("Stopped by the kill switch.").await;
        let mut stopped_driver = McpServer::new(driver);
        let mut stopped = McpServer::new(Stopped);

        for server_answer in [
            ask(&mut stopped_driver, &call(1, "screenshot", &json!({}))).await,
            ask(&mut stopped, &call(1, "screenshot", &json!({}))).await,
        ] {
            assert_eq!(server_answer["result"]["isError"], true);
            assert_eq!(
                server_answer["result"]["content"][0]["text"],
                "Stopped by the kill switch."
            );
        }
        assert_eq!(backend.calls(), [FakeCall::StartSession, FakeCall::Close]);
    }

    #[tokio::test]
    async fn serve_answers_each_line_until_the_input_ends() {
        let server = server(&FakeBackend::new()).await;
        let input = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n\
            {\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n\
            {\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n";
        let mut output = Vec::new();

        server.serve(&input[..], &mut output).await.unwrap();

        let lines: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1]["id"], 2);
    }
}
