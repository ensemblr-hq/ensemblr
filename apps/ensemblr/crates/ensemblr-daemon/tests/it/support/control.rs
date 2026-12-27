//! The control layer's test helpers (phase 12, Builder A): a daemon on the
//! fake that runs allowed `Bash` calls and makes its control calls, the
//! server and a Session's token read back from that Session's own
//! environment, and a raw HTTP/1.1 client for `/invoke` and `/health`. The
//! token is the one the daemon gave the fake's process, so a call made
//! with it is that Session's.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::timeline::EntryKind;
use ensemblr_fake_harness::{FakeConfig, Script};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::support::sessions::{Follow, World, fake};

/// The scripts the control tests play besides the Session tests'.
const SCRIPTS: [(&str, &str); 2] = [
    (
        "control-env",
        r#"{"step":"tool","name":"Bash","input":{"command":"env | grep ^ENSEMBLR_ | sort"},"result":""}"#,
    ),
    (
        "control-status",
        r#"{"step":"tool","name":"mcp__ensemblr__ensemblr_get_workspace_status","input":{},"result":"scripted"}"#,
    ),
];

/// The Session tests' fake at 50×, running allowed `Bash` calls and
/// making its control calls, with the control scripts.
pub(crate) fn control_fake() -> FakeConfig {
    let base = fake(50.0);
    let mut scripts: BTreeMap<String, Script> = (*base.scripts).clone();
    for (name, text) in SCRIPTS {
        let script = Script::parse(Path::new(&format!("{name}.jsonl")), text).unwrap();
        scripts.insert(name.to_owned(), script);
    }
    FakeConfig {
        scripts: Arc::new(scripts),
        exec_bash: true,
        control_calls: true,
        ..base
    }
}

/// Plays `script` in a new Session until it is idle: the Session and its
/// tool results, in order.
pub(crate) async fn played(world: &World, script: &str) -> (SessionId, Vec<(String, bool)>) {
    let session = world.open(script, "go").await.id;
    let mut follow = world.follow(session).await;
    follow.until_idle().await;
    (session, tool_results(&follow))
}

/// The outputs of the tool results `follow` has seen, in order, each with
/// whether it is an error.
pub(crate) fn tool_results(follow: &Follow) -> Vec<(String, bool)> {
    follow
        .kinds()
        .into_iter()
        .filter_map(|kind| match kind {
            EntryKind::ToolResult {
                output, is_error, ..
            } => Some((output.clone(), *is_error)),
            _ => None,
        })
        .collect()
}

/// The output of the first tool result `follow` has seen: the dump's.
pub(crate) fn first_result(follow: &Follow) -> String {
    tool_results(follow)
        .into_iter()
        .next()
        .map(|(output, _)| output)
        .expect("the dump's result")
}

/// The control server and a Session's token, as that Session's
/// environment has them.
#[derive(Debug, Clone)]
pub(crate) struct Endpoint {
    /// The Session whose token it is.
    pub(crate) session: SessionId,
    /// `127.0.0.1:<port>`.
    pub(crate) address: String,
    /// The token.
    pub(crate) token: String,
    /// Every `ENSEMBLR_*` the Session's process has.
    pub(crate) variables: BTreeMap<String, String>,
}

/// Opens a Session that dumps its environment, and reads the control
/// layer's variables back from it.
pub(crate) async fn endpoint(world: &World) -> Endpoint {
    let (session, results) = played(world, "control-env").await;
    let (dump, _) = results.first().expect("the dump's result");
    Endpoint::from_dump(session, dump)
}

impl Endpoint {
    /// Reads the endpoint of `session` from `dump`, what its `env` printed.
    pub(crate) fn from_dump(session: SessionId, dump: &str) -> Self {
        let variables: BTreeMap<String, String> = dump
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        let address = variables["ENSEMBLR_CONTROL_URL"]
            .strip_prefix("http://")
            .unwrap()
            .to_owned();
        let token = variables["ENSEMBLR_CONTROL_TOKEN"].clone();
        Self {
            session,
            address,
            token,
            variables,
        }
    }
}

/// An HTTP answer: its status and body.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) body: Vec<u8>,
}

impl Answer {
    pub(crate) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
}

/// Sends `method path` with `body` and `token`, if any, and reads the
/// answer.
pub(crate) async fn http(
    address: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: &str,
) -> Answer {
    let auth = token.map_or_else(String::new, |token| {
        format!("Authorization: Bearer {token}\r\n")
    });
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\n{auth}Content-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut read = Vec::new();
    stream.read_to_end(&mut read).await.unwrap();
    let split = read
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap();
    let status = String::from_utf8_lossy(&read[..split])
        .split(' ')
        .nth(1)
        .and_then(|code| code.parse().ok())
        .unwrap();
    Answer {
        status,
        body: read[split + 4..].to_vec(),
    }
}

/// Calls `op` with `args` as `endpoint`'s Session: the wire answer.
pub(crate) async fn invoke(endpoint: &Endpoint, op: &str, args: &Value) -> Value {
    let body = json!({"op": op, "args": args}).to_string();
    let answer = http(
        &endpoint.address,
        "POST",
        "/invoke",
        Some(&endpoint.token),
        &body,
    )
    .await;
    assert_eq!(
        answer.status,
        200,
        "{op}: {}",
        String::from_utf8_lossy(&answer.body)
    );
    answer.json()
}

/// `invoke`'s result, which must be `ok`.
pub(crate) async fn ok(endpoint: &Endpoint, op: &str, args: &Value) -> Value {
    let answer = invoke(endpoint, op, args).await;
    assert_eq!(answer["ok"], true, "{op}: {answer}");
    answer["result"].clone()
}

/// `invoke`'s refusal code, which must be one.
pub(crate) async fn refused(endpoint: &Endpoint, op: &str, args: &Value) -> (String, String) {
    let answer = invoke(endpoint, op, args).await;
    assert_eq!(answer["ok"], false, "{op}: {answer}");
    (
        answer["code"].as_str().unwrap().to_owned(),
        answer["error"].as_str().unwrap().to_owned(),
    )
}
