//! A fake Ensemblr control server for the Concierge Bridge tests. It runs
//! only on a temporary loopback address, writes its discovery file into a
//! temporary directory and records the Bridge's observable calls.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use ensemblr_bridge::ops::{APPROVE_SETTINGS, MINT, RELEASE, RENEW, TAKE, TAKE_MAX};
use ensemblr_bridge::{
    Ack, ApproveConciergeSettings, Approved, ConciergeMessage, ControlFile, MintConciergeToken,
    Minted, ReleaseConciergeToken, Released, RenewConciergeToken, Renewed, TakeConciergeMessages,
    Taken,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::timeout;

const BRIDGE_TOKEN: &str = "0123456789abcdef0123456789abcdef";

#[derive(Debug, Default)]
struct Recorded {
    mints: Vec<MintConciergeToken>,
    releases: Vec<ReleaseConciergeToken>,
    renewals: Vec<RenewConciergeToken>,
    approvals: Vec<ApproveConciergeSettings>,
    acks: Vec<Ack>,
    mcp_authorizations: Vec<String>,
}

#[derive(Debug, Default)]
struct Inner {
    recorded: Mutex<Recorded>,
    messages: Mutex<VecDeque<ConciergeMessage>>,
    ready: Notify,
    polls: AtomicUsize,
    open_polls: AtomicUsize,
    renew_failures: AtomicUsize,
    next_token: AtomicU64,
    live_tokens: Mutex<HashSet<String>>,
    bridge_token: Mutex<String>,
}

/// A fake Ensemblr whose control file and all state live below [`Self::root`].
pub(crate) struct FakeEnsemblr {
    directory: TempDir,
    file: PathBuf,
    port: u16,
    inner: Arc<Inner>,
    server: JoinHandle<()>,
}

impl FakeEnsemblr {
    /// Starts the fake on `127.0.0.1:0` and writes a private control file.
    pub(crate) async fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let file = directory.path().join(ensemblr_bridge::file::FILE_NAME);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let inner = Arc::new(Inner {
            bridge_token: Mutex::new(BRIDGE_TOKEN.to_owned()),
            ..Inner::default()
        });
        let app = Router::new()
            .route("/health", get(health))
            .route("/invoke", post(invoke))
            .route("/mcp", post(mcp))
            .with_state(Arc::clone(&inner));
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        write_control(&file, port, BRIDGE_TOKEN);
        Self {
            directory,
            file,
            port,
            inner,
            server,
        }
    }

    /// The discovery file Concierge reads.
    pub(crate) fn file(&self) -> &Path {
        &self.file
    }

    /// The temporary root holding every file the fake uses.
    pub(crate) fn root(&self) -> &Path {
        self.directory.path()
    }

    /// The loopback port named by the discovery file.
    pub(crate) fn port(&self) -> u16 {
        self.port
    }

    /// Rewrites the discovery file with `token`, as an Ensemblr restart
    /// would. The server accepts only [`BRIDGE_TOKEN`].
    pub(crate) fn write_token(&self, token: &str) {
        write_control(&self.file, self.port, token);
    }

    /// Rewrites the control file with a new token and makes the fake
    /// accept it, as a new Ensemblr daemon run would.
    pub(crate) fn rotate_token(&self, token: &str) {
        token.clone_into(&mut self.inner.bridge_token.lock().unwrap());
        self.inner.live_tokens.lock().unwrap().clear();
        write_control(&self.file, self.port, token);
    }

    /// Writes the current live endpoint back after [`Self::remove_file`].
    pub(crate) fn restore_file(&self) {
        let token = self.inner.bridge_token.lock().unwrap().clone();
        write_control(&self.file, self.port, &token);
    }

    /// Removes the discovery file, as a clean Ensemblr stop does.
    pub(crate) fn remove_file(&self) {
        fs::remove_file(&self.file).unwrap();
    }

    /// The Task-token mint requests, oldest first.
    pub(crate) fn mints(&self) -> Vec<MintConciergeToken> {
        self.recorded(|recorded| recorded.mints.clone())
    }

    /// The Task tokens Concierge released, oldest first.
    pub(crate) fn releases(&self) -> Vec<String> {
        self.recorded(|recorded| {
            recorded
                .releases
                .iter()
                .map(|release| release.token.clone())
                .collect()
        })
    }

    /// The Task-token renewal requests, oldest first, including refused
    /// attempts.
    pub(crate) fn renewals(&self) -> Vec<String> {
        self.recorded(|recorded| {
            recorded
                .renewals
                .iter()
                .map(|renewal| renewal.token.clone())
                .collect()
        })
    }

    /// The settings approvals Ensemblr accepted, oldest first.
    pub(crate) fn approvals(&self) -> Vec<ApproveConciergeSettings> {
        self.recorded(|recorded| recorded.approvals.clone())
    }

    /// Makes the next `count` renewal attempts fail transiently.
    pub(crate) fn fail_renewals(&self, count: usize) {
        self.inner.renew_failures.store(count, Ordering::Release);
    }

    /// Makes a Task token unknown, as expiry or a replacement mint does.
    pub(crate) fn expire(&self, token: &str) {
        self.inner.live_tokens.lock().unwrap().remove(token);
    }

    /// How many `takeConciergeMessages` calls reached the fake.
    pub(crate) fn polls(&self) -> usize {
        self.inner.polls.load(Ordering::Acquire)
    }

    /// How many `takeConciergeMessages` handlers still hold an open client.
    pub(crate) fn open_polls(&self) -> usize {
        self.inner.open_polls.load(Ordering::Acquire)
    }

    /// The acknowledgements Concierge sent, oldest first.
    pub(crate) fn acks(&self) -> Vec<Ack> {
        self.recorded(|recorded| recorded.acks.clone())
    }

    /// The Authorization values presented to `/mcp`, oldest first.
    pub(crate) fn mcp_authorizations(&self) -> Vec<String> {
        self.recorded(|recorded| recorded.mcp_authorizations.clone())
    }

    /// Makes `message` available to the open or next long poll.
    pub(crate) fn push(&self, message: ConciergeMessage) {
        self.inner.messages.lock().unwrap().push_back(message);
        self.inner.ready.notify_waiters();
    }

    fn recorded<T>(&self, read: impl FnOnce(&Recorded) -> T) -> T {
        read(&self.inner.recorded.lock().unwrap())
    }
}

impl Drop for FakeEnsemblr {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn write_control(path: &Path, port: u16, token: &str) {
    fs::write(path, ControlFile::new(port, token).to_json()).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}

async fn health(State(inner): State<Arc<Inner>>, headers: HeaderMap) -> (StatusCode, Json<Value>) {
    let authorized = {
        let token = inner.bridge_token.lock().unwrap();
        authorized(&headers, &token)
    };
    if authorized {
        (StatusCode::OK, Json(json!({"ok": true})))
    } else {
        (StatusCode::UNAUTHORIZED, Json(Value::Null))
    }
}

async fn invoke(
    State(inner): State<Arc<Inner>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let authorized = {
        let token = inner.bridge_token.lock().unwrap();
        authorized(&headers, &token)
    };
    if !authorized {
        return (StatusCode::UNAUTHORIZED, Json(Value::Null));
    }
    let Some(op) = body.get("op").and_then(Value::as_str) else {
        return ok(refused("invalid-args", "The op is missing."));
    };
    let args = body.get("args").cloned().unwrap_or(Value::Null);
    match op {
        MINT => match serde_json::from_value::<MintConciergeToken>(args) {
            Ok(args) => {
                inner.recorded.lock().unwrap().mints.push(args);
                let token = format!(
                    "{:032x}",
                    inner.next_token.fetch_add(1, Ordering::AcqRel) + 1
                );
                inner.live_tokens.lock().unwrap().insert(token.clone());
                ok(success(&Minted { token }))
            }
            Err(_) => ok(refused("invalid-args", "The mint arguments are invalid.")),
        },
        RELEASE => match serde_json::from_value::<ReleaseConciergeToken>(args) {
            Ok(args) => {
                let released = inner.live_tokens.lock().unwrap().remove(&args.token);
                inner.recorded.lock().unwrap().releases.push(args);
                ok(success(&Released { released }))
            }
            Err(_) => ok(refused(
                "invalid-args",
                "The release arguments are invalid.",
            )),
        },
        RENEW => match serde_json::from_value::<RenewConciergeToken>(args) {
            Ok(args) => {
                let transient = inner
                    .renew_failures
                    .try_update(Ordering::AcqRel, Ordering::Acquire, |remaining| {
                        remaining.checked_sub(1)
                    })
                    .is_ok();
                let renewed = inner.live_tokens.lock().unwrap().contains(&args.token);
                inner.recorded.lock().unwrap().renewals.push(args);
                if transient {
                    ok(refused("internal", "The renewal failed transiently."))
                } else if renewed {
                    ok(success(&Renewed { renewed: true }))
                } else {
                    ok(refused(
                        "denied-permission",
                        "The Concierge Task token is unknown or expired.",
                    ))
                }
            }
            Err(_) => ok(refused(
                "invalid-args",
                "The renewal arguments are invalid.",
            )),
        },
        APPROVE_SETTINGS => match serde_json::from_value::<ApproveConciergeSettings>(args) {
            Ok(args) if inner.live_tokens.lock().unwrap().contains(&args.token) => {
                inner.recorded.lock().unwrap().approvals.push(args);
                ok(success(&Approved { approved: true }))
            }
            Ok(_) => ok(refused(
                "denied-permission",
                "The Concierge Task token is unknown or expired.",
            )),
            Err(_) => ok(refused(
                "invalid-args",
                "The approval arguments are invalid.",
            )),
        },
        TAKE => match serde_json::from_value::<TakeConciergeMessages>(args) {
            Ok(args) => ok(success(&take(&inner, args).await)),
            Err(_) => ok(refused("invalid-args", "The take arguments are invalid.")),
        },
        _ => ok(refused(
            "denied-scope",
            "The Bridge token cannot call that op.",
        )),
    }
}

async fn take(inner: &Inner, args: TakeConciergeMessages) -> Taken {
    struct Open<'a>(&'a AtomicUsize);

    impl Drop for Open<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::AcqRel);
        }
    }

    inner.polls.fetch_add(1, Ordering::AcqRel);
    inner.open_polls.fetch_add(1, Ordering::AcqRel);
    let _open = Open(&inner.open_polls);
    let wait = Duration::from_millis(u64::from(args.wait_ms()));
    inner.recorded.lock().unwrap().acks.extend(args.acks);
    let notified = inner.ready.notified();
    if inner.messages.lock().unwrap().is_empty() {
        let _elapsed = timeout(wait, notified).await;
    }
    let messages = {
        let mut messages = inner.messages.lock().unwrap();
        let count = messages.len().min(TAKE_MAX);
        messages.drain(..count).collect()
    };
    Taken { messages }
}

async fn mcp(
    State(inner): State<Arc<Inner>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let authorization = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    inner
        .recorded
        .lock()
        .unwrap()
        .mcp_authorizations
        .push(authorization.clone());
    let token = authorization.strip_prefix("Bearer ").unwrap_or_default();
    if !inner.live_tokens.lock().unwrap().contains(token) {
        return (StatusCode::UNAUTHORIZED, Json(Value::Null));
    }
    let id = body.get("id").cloned().unwrap_or(Value::Null);
    (
        StatusCode::OK,
        Json(json!({"jsonrpc": "2.0", "id": id, "result": {"tools": []}})),
    )
}

fn authorized(headers: &HeaderMap, token: &str) -> bool {
    headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value == format!("Bearer {token}"))
}

fn success(result: &impl serde::Serialize) -> Value {
    json!({"ok": true, "result": result})
}

fn refused(code: &str, error: &str) -> Value {
    json!({"ok": false, "code": code, "error": error})
}

fn ok(body: Value) -> (StatusCode, Json<Value>) {
    (StatusCode::OK, Json(body))
}
