//! `FakeConfig::control_calls`: a scripted tool call named
//! `mcp__ensemblr__ensemblr_<op>` goes to Ensemblr's control server, as a
//! Claude Code session's MCP client would send it, and its answer is the
//! call's result. The server and the token come from the session's
//! environment (`ENSEMBLR_CONTROL_URL`, `ENSEMBLR_CONTROL_TOKEN`), exactly
//! as the daemon gives them to a real Harness; the call is `POST /invoke`
//! with `{op, args}`, written by hand on a loopback socket. A refusal is a
//! tool error whose text is the envelope, as `tools/call` answers.

use std::ffi::OsString;
use std::fmt;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// How a Claude Code session spells a control tool.
const PREFIX: &str = "mcp__ensemblr__ensemblr_";
/// The variables the daemon sets on a Harness that may call the server.
const URL: &str = "ENSEMBLR_CONTROL_URL";
const TOKEN: &str = "ENSEMBLR_CONTROL_TOKEN";

/// One call to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Request {
    /// The op, in camelCase.
    pub(crate) op: String,
    /// Its arguments, as the script gives them.
    pub(crate) args: Value,
}

/// The op a tool named `tool` calls, if it is a control tool:
/// `mcp__ensemblr__ensemblr_get_workspace_status` → `getWorkspaceStatus`.
pub(crate) fn op(tool: &str) -> Option<String> {
    let snake = tool.strip_prefix(PREFIX)?;
    let mut op = String::with_capacity(snake.len());
    let mut upper = false;
    for letter in snake.chars() {
        if letter == '_' {
            upper = true;
        } else if upper {
            op.extend(letter.to_uppercase());
            upper = false;
        } else {
            op.push(letter);
        }
    }
    (!op.is_empty()).then_some(op)
}

/// Where the server is and the token to show it.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Endpoint {
    /// `127.0.0.1:<port>`.
    address: String,
    token: String,
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Endpoint")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl Endpoint {
    /// The server `environment` names, the last value of each variable
    /// winning, if it names a loopback one and a token.
    pub(crate) fn from(environment: &[(OsString, Option<OsString>)]) -> Option<Self> {
        let value = |name: &str| {
            environment
                .iter()
                .rev()
                .find(|(known, _)| known == name)
                .and_then(|(_, value)| value.as_ref())
                .and_then(|value| value.to_str())
                .map(str::to_owned)
        };
        let address = value(URL)?.strip_prefix("http://")?.to_owned();
        let token = value(TOKEN)?;
        address
            .starts_with("127.0.0.1:")
            .then_some(Self { address, token })
    }
}

/// Makes `request` on `endpoint`: the result's JSON, or the refusal's
/// envelope as an error.
pub(crate) async fn invoke(endpoint: Endpoint, request: Request) -> (String, bool) {
    match send(&endpoint, &request).await {
        Ok(answer) => match answer.get("ok").and_then(Value::as_bool) {
            Some(true) => (
                answer
                    .get("result")
                    .cloned()
                    .unwrap_or(Value::Null)
                    .to_string(),
                false,
            ),
            _ => (answer.to_string(), true),
        },
        Err(error) => (
            json!({"ok": false, "code": "internal", "error": error}).to_string(),
            true,
        ),
    }
}

/// The server's answer to `request`, as JSON.
async fn send(endpoint: &Endpoint, request: &Request) -> Result<Value, String> {
    let body = json!({"op": request.op, "args": request.args}).to_string();
    let head = format!(
        "POST /invoke HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        endpoint.address,
        endpoint.token,
        body.len()
    );
    let mut stream = TcpStream::connect(&endpoint.address)
        .await
        .map_err(|error| format!("the control server didn't answer: {error}"))?;
    stream
        .write_all(format!("{head}{body}").as_bytes())
        .await
        .map_err(|error| format!("the call didn't go: {error}"))?;
    let mut read = Vec::new();
    stream
        .read_to_end(&mut read)
        .await
        .map_err(|error| format!("the answer didn't come: {error}"))?;
    let start = read
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or("the answer had no body")?;
    serde_json::from_slice(read.get(start + 4..).unwrap_or_default())
        .map_err(|error| format!("the answer wasn't JSON: {error}"))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{Endpoint, op};

    #[test]
    fn a_control_tools_op_is_its_name_in_camel_case() {
        assert_eq!(
            op("mcp__ensemblr__ensemblr_get_workspace_status").as_deref(),
            Some("getWorkspaceStatus")
        );
        assert_eq!(
            op("mcp__ensemblr__ensemblr_list_models").as_deref(),
            Some("listModels")
        );
        assert_eq!(op("mcp__notes__search"), None);
        assert_eq!(op("Bash"), None);
    }

    #[test]
    fn only_a_loopback_server_with_a_token_is_called() {
        let env = |url: &str| {
            vec![
                (
                    OsString::from("ENSEMBLR_CONTROL_URL"),
                    Some(OsString::from(url)),
                ),
                (
                    OsString::from("ENSEMBLR_CONTROL_TOKEN"),
                    Some(OsString::from("ab")),
                ),
            ]
        };
        assert!(Endpoint::from(&env("http://127.0.0.1:4100")).is_some());
        assert!(Endpoint::from(&env("http://example.com:80")).is_none());
        assert!(Endpoint::from(&env("https://127.0.0.1:1")).is_none());
        assert!(Endpoint::from(&[]).is_none());
        let shown = format!("{:?}", Endpoint::from(&env("http://127.0.0.1:1")));
        assert!(!shown.contains("ab\""), "{shown}");
    }
}
