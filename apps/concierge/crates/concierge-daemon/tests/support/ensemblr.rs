//! A fake Ensemblr control server for the Ensemblr Bridge tests. It runs
//! only on a temporary loopback address, writes its discovery file into a
//! temporary directory and records the Bridge's observable calls. It has
//! one Project, [`PROJECT`], until a test gives it others.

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
use ensemblr_bridge::ops::{
    APPROVE_SETTINGS, EnsemblrProject, LIST_PROJECTS, MINT, Projects, RELEASE, RENEW, TAKE,
    TAKE_MAX,
};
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

/// The id and name of the one Project the fake starts with.
pub(crate) const PROJECT: (&str, &str) = ("p-1", "Shop");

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
    projects: Mutex<Vec<EnsemblrProject>>,
    /// A Project every mint answers whether it was asked for or not.
    unrequested: Mutex<Option<EnsemblrProject>>,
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
            projects: Mutex::new(vec![project(PROJECT.0, PROJECT.1)]),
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
        write_control(&file, port, BRIDGE_TOKEN, VERSION);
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

    /// The root its control file names, where Ensemblr keeps its Projects'
    /// clones and Workspaces: a directory in [`Self::root`], there once
    /// [`Self::make_root`] makes it. No Task writes a root that is there.
    pub(crate) fn ensemblr_root(&self) -> PathBuf {
        self.directory.path().join(ROOT)
    }

    /// Makes [`Self::ensemblr_root`], canonical, and returns it.
    pub(crate) fn make_root(&self) -> PathBuf {
        fs::create_dir(self.ensemblr_root()).unwrap();
        fs::canonicalize(self.ensemblr_root()).unwrap()
    }

    /// Writes the control file again as Ensemblr `version` writes it.
    pub(crate) fn write_version(&self, version: &str) {
        let token = self.inner.bridge_token.lock().unwrap().clone();
        write_control(&self.file, self.port, &token, version);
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
        write_control(&self.file, self.port, token, VERSION);
    }

    /// Rewrites the control file with a new token and makes the fake
    /// accept it, as a new Ensemblr daemon run would.
    pub(crate) fn rotate_token(&self, token: &str) {
        token.clone_into(&mut self.inner.bridge_token.lock().unwrap());
        self.inner.live_tokens.lock().unwrap().clear();
        write_control(&self.file, self.port, token, VERSION);
    }

    /// Writes the current live endpoint back after [`Self::remove_file`].
    pub(crate) fn restore_file(&self) {
        let token = self.inner.bridge_token.lock().unwrap().clone();
        write_control(&self.file, self.port, &token, VERSION);
    }

    /// Removes the discovery file, as a clean Ensemblr stop does.
    pub(crate) fn remove_file(&self) {
        fs::remove_file(&self.file).unwrap();
    }

    /// Makes [`Self::ensemblr_root`], a clone outside it and the
    /// Workspaces' directory inside it, each canonical, and has every mint
    /// name them for each of the fake's Projects (ADR 0187). Returns the
    /// clone and the Workspaces' directory.
    pub(crate) fn make_places(&self) -> (PathBuf, PathBuf) {
        let root = self.make_root();
        let checkout = self.directory.path().join("code/shop");
        let workspaces = root.join("workspaces/shop");
        fs::create_dir_all(&checkout).unwrap();
        fs::create_dir_all(&workspaces).unwrap();
        let checkout = fs::canonicalize(checkout).unwrap();
        for project in self.inner.projects.lock().unwrap().iter_mut() {
            project.checkout = Some(checkout.clone());
            project.workspaces = Some(workspaces.clone());
        }
        (checkout, workspaces)
    }

    /// Has every mint also answer an unlinked Project, one no mint asked
    /// for, with a clone in a new directory, as an Ensemblr that doesn't
    /// filter would. Returns that directory, canonical.
    pub(crate) fn answer_unrequested_project(&self, id: &str, name: &str) -> PathBuf {
        let checkout = self.directory.path().join("code/unlinked");
        fs::create_dir_all(&checkout).unwrap();
        let checkout = fs::canonicalize(checkout).unwrap();
        let mut unrequested = project(id, name);
        unrequested.checkout = Some(checkout.clone());
        *self.inner.unrequested.lock().unwrap() = Some(unrequested);
        checkout
    }

    /// Makes the fake's Projects `projects`, each an id and a name.
    pub(crate) fn set_projects(&self, projects: &[(&str, &str)]) {
        *self.inner.projects.lock().unwrap() = projects
            .iter()
            .map(|(id, name)| project(id, name))
            .collect();
    }

    /// Sets `origin` for every fake Project and returns nothing.
    pub(crate) fn set_origin(&self, origin: &str) {
        let projects = self
            .inner
            .projects
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .map(|project| EnsemblrProject {
                origin: Some(origin.to_owned()),
                ..project
            })
            .collect();
        *self.inner.projects.lock().unwrap() = projects;
    }

    /// The Ensemblr Projects each mint asked for, oldest first.
    pub(crate) fn mint_scopes(&self) -> Vec<Vec<String>> {
        self.recorded(|recorded| {
            recorded
                .mints
                .iter()
                .map(|mint| mint.projects.clone())
                .collect()
        })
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

/// The version both apps are, which the fake's file names.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Ensemblr's root, in the fake's directory.
const ROOT: &str = "Ensemblr";

fn write_control(path: &Path, port: u16, token: &str, version: &str) {
    let directory = path.parent().unwrap().join(ROOT);
    let control = ControlFile::new(port, token, version, directory.to_str().unwrap());
    fs::write(path, control.to_json()).unwrap();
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
        MINT => mint(&inner, args),
        LIST_PROJECTS => ok(success(&Projects {
            projects: inner.projects.lock().unwrap().clone(),
        })),
        RELEASE => release(&inner, args),
        RENEW => renew(&inner, args),
        APPROVE_SETTINGS => approve_settings(&inner, args),
        TAKE => take_messages(&inner, args).await,
        _ => ok(refused(
            "denied-scope",
            "The Bridge token cannot call that op.",
        )),
    }
}

fn mint(inner: &Inner, args: Value) -> (StatusCode, Json<Value>) {
    let Ok(args) = serde_json::from_value::<MintConciergeToken>(args) else {
        return ok(refused("invalid-args", "The mint arguments are invalid."));
    };
    inner.recorded.lock().unwrap().mints.push(args.clone());
    let mut known: Vec<EnsemblrProject> = inner
        .projects
        .lock()
        .unwrap()
        .iter()
        .filter(|project| args.projects.contains(&project.project_id))
        .cloned()
        .collect();
    let unrequested = inner.unrequested.lock().unwrap().clone();
    known.extend(unrequested.filter(|_| !known.is_empty()));
    if known.is_empty() {
        return ok(refused(
            "not-found",
            "Ensemblr knows none of those Projects.",
        ));
    }
    let token = format!(
        "{:032x}",
        inner.next_token.fetch_add(1, Ordering::AcqRel) + 1
    );
    inner.live_tokens.lock().unwrap().insert(token.clone());
    ok(success(&Minted {
        token,
        projects: known,
    }))
}

fn release(inner: &Inner, args: Value) -> (StatusCode, Json<Value>) {
    let Ok(args) = serde_json::from_value::<ReleaseConciergeToken>(args) else {
        return ok(refused(
            "invalid-args",
            "The release arguments are invalid.",
        ));
    };
    let released = inner.live_tokens.lock().unwrap().remove(&args.token);
    inner.recorded.lock().unwrap().releases.push(args);
    ok(success(&Released { released }))
}

fn renew(inner: &Inner, args: Value) -> (StatusCode, Json<Value>) {
    let Ok(args) = serde_json::from_value::<RenewConciergeToken>(args) else {
        return ok(refused(
            "invalid-args",
            "The renewal arguments are invalid.",
        ));
    };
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

fn approve_settings(inner: &Inner, args: Value) -> (StatusCode, Json<Value>) {
    let Ok(args) = serde_json::from_value::<ApproveConciergeSettings>(args) else {
        return ok(refused(
            "invalid-args",
            "The approval arguments are invalid.",
        ));
    };
    if !inner.live_tokens.lock().unwrap().contains(&args.token) {
        return ok(refused(
            "denied-permission",
            "The Concierge Task token is unknown or expired.",
        ));
    }
    inner.recorded.lock().unwrap().approvals.push(args);
    ok(success(&Approved { approved: true }))
}

async fn take_messages(inner: &Inner, args: Value) -> (StatusCode, Json<Value>) {
    match serde_json::from_value::<TakeConciergeMessages>(args) {
        Ok(args) => ok(success(&take(inner, args).await)),
        Err(_) => ok(refused("invalid-args", "The take arguments are invalid.")),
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
/// Returns an Ensemblr Project fixture for the supplied identifiers.
fn project(id: &str, name: &str) -> EnsemblrProject {
    EnsemblrProject {
        origin: None,
        project_id: id.to_owned(),
        name: name.to_owned(),
        checkout: None,
        workspaces: None,
    }
}
