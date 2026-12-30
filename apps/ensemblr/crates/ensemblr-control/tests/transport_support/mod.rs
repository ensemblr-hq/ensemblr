//! A real server on a stub [`Dispatch`], and a raw HTTP/1.1 client, for
//! the transport and MCP tests: raw, so a test can send any `Host`, a body
//! with no `Content-Length`, or hang up mid-call.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_control::audience::{Audience, AudienceKind};
use ensemblr_control::origin::{Origin, OriginKind, Token};
use ensemblr_control::registry::Registry;
use ensemblr_control::server::{self, Config, Running};
use ensemblr_control::{Code, Dispatch, Envelope, Op, OpArgs, Pending};
use ensemblr_core::control::{Delegation, Lineage};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_policy::Spelling;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Long enough for a slow machine, short enough that a hang fails.
pub(crate) const PATIENCE: Duration = Duration::from_secs(10);

/// What the stub saw happen to its calls.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    /// Calls that started, by op.
    pub(crate) started: Vec<Op>,
    /// Calls dropped before they answered.
    pub(crate) dropped: Vec<Op>,
    /// Calls that ran to their answer.
    pub(crate) finished: Vec<Op>,
}

/// A dispatcher whose ops behave as the tests need: a status answers at
/// once, `set_name` is refused as withheld, the waits wait until dropped
/// (`wait_for_job` answers after 150 ms), `list_models` takes 300 ms and
/// `list_run_scripts`, which has a deadline, never answers.
#[derive(Debug, Default)]
pub(crate) struct Stub {
    pub(crate) seen: Mutex<Seen>,
}

/// Marks a call dropped unless it finished.
struct Watch {
    stub: Arc<Stub>,
    op: Op,
    done: bool,
}

impl Drop for Watch {
    fn drop(&mut self) {
        let mut seen = self.stub.seen.lock().unwrap();
        if self.done {
            seen.finished.push(self.op);
        } else {
            seen.dropped.push(self.op);
        }
    }
}

/// The stub as the server holds it.
#[derive(Debug, Clone)]
pub(crate) struct Shared(pub(crate) Arc<Stub>);

impl Dispatch for Shared {
    fn audience(&self, origin: &Origin) -> Audience {
        Audience {
            memory: ensemblr_control::audience::MemoryUse::Off,
            kind: match (&origin.kind, origin.lineage.depth) {
                (OriginKind::Terminal { .. }, _) => AudienceKind::Terminal,
                (OriginKind::Automation { .. }, _) => AudienceKind::Automation,
                (_, 2) => AudienceKind::Leaf,
                _ => AudienceKind::Root,
            },
            has_chat_tab: origin.has_chat_tab,
            delegation: Delegation::Ensemblr,
            review: false,
            concierge_tree: false,
        }
    }

    /// Records that `args`' op started and returns a future behaving as
    /// [`Stub`] says. The future owns the whole [`Watch`], so dropping it marks
    /// the call dropped.
    fn call(&self, _origin: Arc<Origin>, args: OpArgs) -> Pending {
        let op = args.op();
        let stub = Arc::clone(&self.0);
        stub.seen.lock().unwrap().started.push(op);
        let watch = Watch {
            stub,
            op,
            done: false,
        };
        Box::pin(async move {
            let mut watch = watch;
            let reply = match op {
                Op::GetWorkspaceStatus => Ok(json!({"workspaceId": "w", "status": "in-progress"})),
                Op::SetName => Err(Envelope::new(Code::DeniedScope, "Withheld from you.")),
                Op::WaitForJob => {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    Ok(json!({"jobs": []}))
                }
                Op::ListModels => {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    Ok(json!({"models": []}))
                }
                Op::WaitForAgents | Op::AskUserQuestion | Op::RunQueued | Op::ListRunScripts => {
                    std::future::pending::<()>().await;
                    Ok(Value::Null)
                }
                _ => Ok(json!({})),
            };
            watch.done = true;
            reply
        })
    }
}

/// A server on the stub, with one Session's token minted.
pub(crate) struct Served {
    pub(crate) running: Running,
    pub(crate) registry: Arc<Registry>,
    pub(crate) stub: Arc<Stub>,
    pub(crate) token: Token,
}

impl Served {
    /// The server's port.
    pub(crate) fn port(&self) -> u16 {
        self.running.port()
    }

    /// Waits until the stub has seen `op` happen as `what` says.
    pub(crate) async fn until(&self, what: Happened, op: Op) {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while !self.happened(what, op) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "{op:?} never happened"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

/// What happened to a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Happened {
    Started,
    Dropped,
    Finished,
}

impl Served {
    /// Whether `op` has `what` happen to it.
    pub(crate) fn happened(&self, what: Happened, op: Op) -> bool {
        let seen = self.stub.seen.lock().unwrap();
        let list = match what {
            Happened::Started => &seen.started,
            Happened::Dropped => &seen.dropped,
            Happened::Finished => &seen.finished,
        };
        list.contains(&op)
    }
}

/// Starts a server with `config`, a Session's token minted on it.
pub(crate) fn serve(config: Config) -> Served {
    let registry = Arc::new(Registry::default());
    let stub = Arc::new(Stub::default());
    let running = server::start(
        config,
        Arc::clone(&registry),
        Arc::new(Shared(Arc::clone(&stub))),
    )
    .unwrap();
    let session: SessionId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71".parse().unwrap();
    let workspace: WorkspaceId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d00".parse().unwrap();
    let token = registry
        .mint(Origin {
            memory: ensemblr_control::audience::MemoryUse::Off,
            kind: OriginKind::Session {
                session,
                harness: HarnessId::ClaudeCode,
            },
            workspace: Some(workspace),
            lineage: Lineage::ROOT,
            has_chat_tab: true,
            spelling: Spelling::Mcp,
        })
        .unwrap();
    Served {
        running,
        registry,
        stub,
        token,
    }
}

/// An HTTP answer.
#[derive(Debug)]
pub(crate) struct Answer {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
}

impl Answer {
    /// The header `name`'s value, if sent.
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The body as JSON.
    pub(crate) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    /// The body as text.
    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// A request's head: `method path`, `host`, the token if any, more
/// headers, and `Connection: close`.
pub(crate) fn head(
    method: &str,
    path: &str,
    host: &str,
    token: Option<&Token>,
    extra: &[(&str, &str)],
) -> String {
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
    if let Some(token) = token {
        let _ = write!(head, "Authorization: Bearer {}\r\n", token.hex());
    }
    for (name, value) in extra {
        let _ = write!(head, "{name}: {value}\r\n");
    }
    head
}

/// `head` with `body` and its `Content-Length`.
pub(crate) fn with_body(head: &str, body: &str) -> String {
    format!(
        "{head}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

/// A POST of `body` to `path` with the served token, as JSON.
pub(crate) fn post(served: &Served, path: &str, body: &Value, extra: &[(&str, &str)]) -> String {
    let host = format!("127.0.0.1:{}", served.port());
    with_body(
        &head("POST", path, &host, Some(&served.token), extra),
        &body.to_string(),
    )
}

/// Sends `raw` on a new connection to `port` and reads the whole answer.
pub(crate) async fn send(port: u16, raw: &[u8]) -> Answer {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    // The server may answer before it reads everything (413).
    let _sent = stream.write_all(raw).await;
    read_answer(&mut stream).await
}

/// Reads one answer from `stream` until the server closes it.
pub(crate) async fn read_answer(stream: &mut TcpStream) -> Answer {
    let mut read = Vec::new();
    let reading = async {
        let mut buffer = [0; 8192];
        loop {
            match stream.read(&mut buffer).await {
                Ok(0) | Err(_) => break,
                Ok(count) => read.extend_from_slice(&buffer[..count]),
            }
        }
    };
    tokio::time::timeout(PATIENCE, reading).await.unwrap();
    parse(&read)
}

/// The answer in `read`, its chunked body joined.
pub(crate) fn parse(read: &[u8]) -> Answer {
    let split = read
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("an answer's head");
    let head = String::from_utf8_lossy(&read[..split]).into_owned();
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|code| code.parse().ok())
        .unwrap();
    let headers: Vec<(String, String)> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
        .collect();
    let rest = &read[split + 4..];
    let chunked = headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("transfer-encoding") && value.eq_ignore_ascii_case("chunked")
    });
    let body = if chunked {
        unchunk(rest)
    } else {
        rest.to_vec()
    };
    Answer {
        status,
        headers,
        body,
    }
}

/// A chunked body's bytes, as far as they came.
fn unchunk(mut rest: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    while let Some(end) = rest.windows(2).position(|window| window == b"\r\n") {
        let size =
            usize::from_str_radix(String::from_utf8_lossy(&rest[..end]).trim(), 16).unwrap_or(0);
        rest = &rest[end + 2..];
        if size == 0 || rest.len() < size {
            body.extend_from_slice(&rest[..size.min(rest.len())]);
            break;
        }
        body.extend_from_slice(&rest[..size]);
        rest = rest.get(size + 2..).unwrap_or_default();
    }
    body
}
