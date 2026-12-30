//! The loopback server (phase 12's §3.2–3.4, ADR 0111; Builder A):
//! `POST /invoke`, `POST /mcp` (stateless streamable HTTP, SSE for the
//! blocking ops), `GET /health`; the Host and Origin guards, bearer auth on
//! every route, the 1 MB body cap, 512 connections, the dispatch deadline.
//! It answers through a [`crate::dispatch::Dispatch`].
//!
//! Each request passes, in order: the Host guard (`127.0.0.1` or
//! `localhost`, any port), the Origin guard (only when the header is sent:
//! a loopback origin), the bearer token (401 `denied-permission` on every
//! route, `/health` included), the body cap (streamed, 413 past it), then
//! its route. Every op's answer is a 200, a refusal included; only the
//! transport answers otherwise (Q2).
//!
//! A call runs on the connection's own task. A non-blocking op past
//! [`Config::deadline`] is detached, not dropped, and answers `timeout`; a
//! blocking op has no deadline. When the caller hangs up, or sends
//! `notifications/cancelled`, the call's future is dropped, so what it
//! held (a questionnaire, a confirmation, a wait) is withdrawn.

mod guard;
mod invoke;
mod listener;
mod mcp;
mod stats;

use std::io;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::Response;
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::task::JoinHandle;

pub use self::mcp::{PROTOCOL_VERSIONS, tool_list};
use crate::args::OpArgs;
use crate::dispatch::{Dispatch, Pending};
use crate::envelope::{Code, Envelope, Reply};
use crate::origin::Origin;
use crate::registry::Registry;

/// The Pi extension (§5): it registers the tools file's tools and posts
/// each call to `/invoke`. The daemon stages it, content-hashed, for
/// `SpawnSettings::extensions`.
pub const PI_EXTENSION: &str = include_str!("../assets/pi/ensemblr-control.ts");

/// What a non-blocking op answers past the deadline.
const TIMED_OUT: &str = "The call outlasted Ensemblr's deadline and is still running, so its \
     effect may still land. Check the state before you retry.";

/// What a request with no live token is told.
const UNKNOWN_TOKEN: &str = "This control token has ended: Ensemblr restarted, or the process it was made for is gone. Your Ensemblr tools come back with your next turn. Finish this one without them and say what is left.";

/// What the server runs with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// A non-blocking op's deadline (`app.agentControl.dispatchTimeoutMs`).
    pub deadline: Duration,
    /// How often a blocking op's SSE stream sends progress or a keepalive.
    pub heartbeat: Duration,
    /// The most connections open at once.
    pub connections: usize,
    /// The largest body, in bytes.
    pub body_limit: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            deadline: Duration::from_secs(120),
            heartbeat: Duration::from_secs(20),
            connections: 512,
            body_limit: 1_000_000,
        }
    }
}

/// The server while it listens; dropping it stops it, and every call in
/// flight with it.
#[derive(Debug)]
pub struct Running {
    port: u16,
    stats: Arc<stats::Stats>,
    task: JoinHandle<()>,
    /// Never sent on: dropped with `Running`, it ends the calls still
    /// running on accepted connections, which aborting `task` leaves be.
    _stop: watch::Sender<()>,
}

impl Running {
    /// The loopback port it listens on.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// `http://127.0.0.1:<port>`, as `ENSEMBLR_CONTROL_URL` carries it.
    #[must_use]
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// How many calls it has answered.
    #[must_use]
    pub fn dispatched(&self) -> u64 {
        self.stats.dispatched()
    }

    /// The p99 of the non-blocking calls it answered, from the request
    /// read to the answer written, in microseconds; 0 before the first.
    #[must_use]
    pub fn dispatch_p99_us(&self) -> u64 {
        self.stats.p99_us()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Starts the server on `127.0.0.1:0`, answering through `dispatch` for
/// the tokens `registry` holds. Call it inside a tokio runtime.
///
/// # Errors
///
/// No runtime, or the socket couldn't be bound.
pub fn start(
    config: Config,
    registry: Arc<Registry>,
    dispatch: Arc<dyn Dispatch>,
) -> io::Result<Running> {
    let runtime = tokio::runtime::Handle::try_current().map_err(io::Error::other)?;
    let bound = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    bound.set_nonblocking(true)?;
    let port = bound.local_addr()?.port();
    let listener = {
        let _entered = runtime.enter();
        tokio::net::TcpListener::from_std(bound)?
    };
    let stats = Arc::new(stats::Stats::default());
    let (stop, stopping) = watch::channel(());
    let app = Arc::new(App {
        config,
        registry,
        dispatch,
        stats: Arc::clone(&stats),
        tools: mcp::Tools::default(),
        inflight: Arc::default(),
        stop: stopping,
    });
    let router = Router::new().fallback(handle).with_state(app);
    let capped = listener::Capped::new(listener, config.connections);
    let task = runtime.spawn(async move {
        if let Err(error) = axum::serve(capped, router).await {
            tracing::error!(%error, "the control server stopped");
        }
    });
    Ok(Running {
        port,
        stats,
        task,
        _stop: stop,
    })
}

/// What every request reads.
struct App {
    config: Config,
    registry: Arc<Registry>,
    dispatch: Arc<dyn Dispatch>,
    stats: Arc<stats::Stats>,
    tools: mcp::Tools,
    inflight: Arc<mcp::Inflight>,
    /// Ends once `Running` is dropped.
    stop: watch::Receiver<()>,
}

/// Resolves once the server is stopped: `Running` dropped its sender.
async fn stopped(mut stop: watch::Receiver<()>) {
    while stop.changed().await.is_ok() {}
}

/// Every request until the server stops; a call still running then is
/// dropped, so what it held is withdrawn (an SSE answer's own stream ends
/// in `mcp::stream`).
async fn handle(State(app): State<Arc<App>>, request: Request) -> Response {
    let stop = app.stop.clone();
    tokio::select! {
        response = route(app, request) => response,
        () = stopped(stop) => status(StatusCode::SERVICE_UNAVAILABLE),
    }
}

/// A request: the guards, the token, the body, the route.
async fn route(app: Arc<App>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    if !guard::host(&parts.headers) || !guard::origin(&parts.headers) {
        return status(StatusCode::FORBIDDEN);
    }
    let presented = guard::bearer(&parts.headers);
    let Some(token) = presented
        .filter(|_| refreshed(&app, presented).is_some())
        .and_then(crate::origin::Token::parse)
    else {
        return unauthorized();
    };
    match (parts.uri.path(), &parts.method) {
        ("/health", &Method::GET) => json(StatusCode::OK, &json!({"ok": true})),
        ("/invoke", &Method::POST) => match read(body, app.config.body_limit).await {
            Ok(bytes) => match refreshed(&app, presented) {
                Some(origin) => invoke::answer(&app, origin, &bytes).await,
                None => unauthorized(),
            },
            Err(refused) => status(refused),
        },
        ("/mcp", &Method::POST) => match read(body, app.config.body_limit).await {
            Ok(bytes) => match refreshed(&app, presented) {
                Some(origin) => mcp::answer(&app, origin, token, &parts.headers, &bytes).await,
                None => unauthorized(),
            },
            Err(refused) => status(refused),
        },
        ("/mcp" | "/invoke", _) => not_allowed("POST"),
        ("/health", _) => not_allowed("GET"),
        _ => status(StatusCode::NOT_FOUND),
    }
}

/// The origin `presented` resolves to now, after the body is in: a token
/// released or re-bound during a slow upload must not dispatch as before.
fn refreshed(app: &App, presented: Option<&str>) -> Option<Arc<Origin>> {
    app.registry.resolve(presented?)
}

/// 401, the answer for a token that isn't (or is no longer) held.
fn unauthorized() -> Response {
    let refused = Envelope::new(Code::DeniedPermission, UNKNOWN_TOKEN);
    json(StatusCode::UNAUTHORIZED, &refused.to_json())
}

/// The body, read as it streams in, never trusting `Content-Length`; 413
/// past `limit`.
async fn read(body: Body, limit: usize) -> Result<Bytes, StatusCode> {
    let mut stream = body.into_data_stream();
    let mut read = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| StatusCode::BAD_REQUEST)?;
        if read.len().saturating_add(chunk.len()) > limit {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }
        read.extend_from_slice(&chunk);
    }
    Ok(Bytes::from(read))
}

/// Runs a call: a non-blocking op under the deadline, a blocking one for
/// as long as it takes. `input` retains the JSON received for parsed `args`
/// from `origin` on `app`.
async fn run(app: &App, origin: Arc<Origin>, args: OpArgs, input: Value) -> Reply {
    let blocking = args.op().def().blocking;
    let pending = app.dispatch.call_with_input(origin, args, input);
    if blocking {
        return pending.await;
    }
    within(app.config.deadline, app.stop.clone(), pending).await
}

/// Returns `pending`'s answer, or `timeout` once `deadline` passes, with the
/// call left running: its effect may still land. It runs until `stop` says
/// the server stopped, which drops it and the daemon state it holds
/// (ADR 0273).
async fn within(deadline: Duration, stop: watch::Receiver<()>, mut pending: Pending) -> Reply {
    if let Ok(reply) = tokio::time::timeout(deadline, &mut pending).await {
        return reply;
    }
    tracing::debug!("a control call outlasted the deadline and runs on, detached");
    tokio::spawn(async move {
        tokio::select! {
            reply = pending => drop(reply),
            () = stopped(stop) => {}
        }
    });
    Err(Envelope::new(Code::Timeout, TIMED_OUT))
}

/// An empty answer with `code`.
fn status(code: StatusCode) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = code;
    response
}

/// 405, naming the one method the route takes.
fn not_allowed(allow: &'static str) -> Response {
    let mut response = status(StatusCode::METHOD_NOT_ALLOWED);
    response
        .headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static(allow));
    response
}

/// `value` as a JSON answer with `code`.
fn json(code: StatusCode, value: &Value) -> Response {
    raw_json(code, value.to_string())
}

/// `text`, already JSON, as an answer with `code`.
fn raw_json(code: StatusCode, text: String) -> Response {
    let mut response = Response::new(Body::from(text));
    *response.status_mut() = code;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    response
}

/// 400 with `error` for a body the transport can't take.
fn bad_request(error: &str) -> Response {
    json(
        StatusCode::BAD_REQUEST,
        &Envelope::new(Code::InvalidArgs, error).to_json(),
    )
}
