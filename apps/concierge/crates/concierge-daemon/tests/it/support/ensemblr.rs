//! A fake Ensemblr control server for the Ensemblr Bridge tests. It runs
//! only on a temporary loopback address, writes its discovery file into a
//! temporary directory and records the Bridge's observable calls. It has
//! one Project, [`PROJECT`], until a test gives it others.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use ensemblr_bridge::ops::{
    APPROVE_SETTINGS, EnsemblrProject, LIST_MEMORIES, LIST_PROJECTS, MINT, Projects, RELEASE,
    RENEW, SharedMemories, SharedMemory, TAKE, TAKE_MAX,
};
use ensemblr_bridge::{
    Ack, ApproveConciergeSettings, Approved, ConciergeMessage, ControlFile, MintConciergeToken,
    Minted, ReleaseConciergeToken, Released, RenewConciergeToken, Renewed, TakeConciergeMessages,
    Taken,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::net::TcpListener;
use tokio::sync::{Notify, watch};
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
    poll_tokens: Vec<String>,
}

#[derive(Debug, Default)]
struct Inner {
    recorded: Mutex<Recorded>,
    messages: Mutex<VecDeque<ConciergeMessage>>,
    ready: Notify,
    online: AtomicBool,
    /// Whether `/health` fails while the calls still answer.
    unhealthy: AtomicBool,
    ack_blocked: AtomicBool,
    ack_ready: Notify,
    release_blocked: AtomicBool,
    release_ready: Notify,
    /// How many releases arrived, for whoever waits for one.
    release_count: watch::Sender<usize>,
    confirming_tasks: Mutex<Vec<String>>,
    polls: AtomicUsize,
    open_polls: AtomicUsize,
    renew_failures: AtomicUsize,
    next_token: AtomicU64,
    live_tokens: Mutex<HashSet<String>>,
    bridge_token: Mutex<String>,
    projects: Mutex<Vec<EnsemblrProject>>,
    /// A Project every mint answers whether it was asked for or not.
    unrequested: Mutex<Option<EnsemblrProject>>,
    /// How many of the next mints are refused.
    mint_failures: AtomicUsize,
    /// Whether mints wait to be answered.
    mints_held: watch::Sender<bool>,
    /// What `listSharedMemories` answers; without any it is refused, as an
    /// Ensemblr without the operation refuses it.
    memories: Mutex<Option<Vec<SharedMemory>>>,
    /// Whether `listSharedMemories` is never answered.
    memories_silent: AtomicBool,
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
    /// Starts the fake on `127.0.0.1:0`, with a private control file of its own.
    pub(crate) async fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let file = directory.path().join(ensemblr_bridge::file::FILE_NAME);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let inner = Arc::new(Inner {
            online: AtomicBool::new(true),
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
    #[cfg(target_os = "linux")]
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

    /// Makes the fake remember `memories` for all repositories.
    pub(crate) fn remember(&self, memories: Vec<SharedMemory>) {
        *self.inner.memories.lock().unwrap() = Some(memories);
    }

    /// Makes the fake never answer a question about its memories.
    pub(crate) fn silence_memories(&self) {
        self.inner.memories_silent.store(true, Ordering::Release);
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

    /// Returns once Concierge has released `token`.
    pub(crate) async fn released(&self, token: &str) {
        let mut count = self.inner.release_count.subscribe();
        count
            .wait_for(|_| self.releases().iter().any(|released| released == token))
            .await
            .unwrap();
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

    /// Makes the next `count` mints be refused.
    pub(crate) fn refuse_mints(&self, count: usize) {
        self.inner.mint_failures.store(count, Ordering::Release);
    }

    /// Keeps every mint unanswered, once recorded, while `held`.
    pub(crate) fn hold_mints(&self, held: bool) {
        self.inner.mints_held.send_replace(held);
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

    /// Returns whether a message poll authenticated with the supplied Bridge `token`.
    pub(crate) fn polled_with(&self, token: &str) -> bool {
        self.recorded(|recorded| recorded.poll_tokens.iter().any(|seen| seen == token))
    }

    /// How many `takeConciergeMessages` handlers still hold an open client.
    pub(crate) fn open_polls(&self) -> usize {
        self.inner.open_polls.load(Ordering::Acquire)
    }

    /// The acknowledgements Concierge sent, oldest first.
    pub(crate) fn acks(&self) -> Vec<Ack> {
        self.recorded(|recorded| recorded.acks.clone())
    }

    /// Makes `message` available to the open or next long poll.
    pub(crate) fn push(&self, message: ConciergeMessage) {
        self.inner.messages.lock().unwrap().push_back(message);
        self.inner.ready.notify_waiters();
    }

    /// Controls HTTP availability with `online`, without rewriting the control file.
    pub(crate) fn set_online(&self, online: bool) {
        self.inner.online.store(online, Ordering::Release);
        self.inner.ready.notify_waiters();
    }

    /// Makes `/health` fail while calls still answer, and wakes the control-file watch.
    pub(crate) fn fail_health(&self) {
        self.inner.unhealthy.store(true, Ordering::Release);
        write_control(
            &self.file,
            self.port,
            &self.inner.bridge_token.lock().unwrap(),
            VERSION,
        );
    }

    /// Blocks or releases acknowledgement responses according to `blocked`.
    pub(crate) fn block_acks(&self, blocked: bool) {
        self.inner.ack_blocked.store(blocked, Ordering::Release);
        self.inner.ack_ready.notify_waiters();
    }

    /// Blocks or releases token-release replies according to `blocked`.
    pub(crate) fn block_releases(&self, blocked: bool) {
        self.inner.release_blocked.store(blocked, Ordering::Release);
        self.inner.release_ready.notify_waiters();
    }

    /// Replaces the confirmation snapshot with `tasks` and wakes the current poll.
    pub(crate) fn set_confirming(&self, tasks: Vec<String>) {
        *self.inner.confirming_tasks.lock().unwrap() = tasks;
        self.inner.ready.notify_waiters();
    }

    /// Offers `messages` together in the next response, preserving their order.
    pub(crate) fn push_batch(&self, messages: Vec<ConciergeMessage>) {
        self.inner.messages.lock().unwrap().extend(messages);
        self.inner.ready.notify_waiters();
    }

    /// Applies `read` to recorded calls and returns its result.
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

/// Returns HTTP health for the supplied fake state and authorization headers.
async fn health(State(inner): State<Arc<Inner>>, headers: HeaderMap) -> (StatusCode, Json<Value>) {
    if !inner.online.load(Ordering::Acquire) || inner.unhealthy.load(Ordering::Acquire) {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(Value::Null));
    }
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

/// Dispatches the JSON Bridge call using the supplied fake state and headers.
async fn invoke(
    State(inner): State<Arc<Inner>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    if !inner.online.load(Ordering::Acquire) {
        return (StatusCode::SERVICE_UNAVAILABLE, Json(Value::Null));
    }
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
        MINT => {
            let answer = mint(&inner, args);
            let mut held = inner.mints_held.subscribe();
            held.wait_for(|held| !held).await.ok();
            answer
        }
        LIST_PROJECTS => ok(success(&Projects {
            projects: inner.projects.lock().unwrap().clone(),
        })),
        LIST_MEMORIES => {
            if inner.memories_silent.load(Ordering::Acquire) {
                std::future::pending::<()>().await;
            }
            let remembered = inner.memories.lock().unwrap().clone();
            remembered.map_or_else(
                || ok(refused("invalid-args", "There is no such op.")),
                |memories| ok(success(&SharedMemories { memories })),
            )
        }
        RELEASE => release(&inner, args).await,
        RENEW => renew(&inner, args),
        APPROVE_SETTINGS => approve_settings(&inner, args),
        TAKE => {
            let token = headers
                .get("authorization")
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default();
            inner
                .recorded
                .lock()
                .unwrap()
                .poll_tokens
                .push(token.strip_prefix("Bearer ").unwrap_or_default().to_owned());
            take_messages(&inner, args).await
        }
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
    let failing = inner
        .mint_failures
        .try_update(Ordering::AcqRel, Ordering::Acquire, |left| {
            left.checked_sub(1)
        });
    if failing.is_ok() {
        return ok(refused("unavailable", "Ensemblr can't mint just now."));
    }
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

/// Revokes the supplied token, records it, and waits for the release reply barrier.
async fn release(inner: &Inner, args: Value) -> (StatusCode, Json<Value>) {
    let Ok(args) = serde_json::from_value::<ReleaseConciergeToken>(args) else {
        return ok(refused(
            "invalid-args",
            "The release arguments are invalid.",
        ));
    };
    let released = inner.live_tokens.lock().unwrap().remove(&args.token);
    inner.recorded.lock().unwrap().releases.push(args);
    inner.release_count.send_modify(|count| *count += 1);
    loop {
        let ready = inner.release_ready.notified();
        if !inner.release_blocked.load(Ordering::Acquire) {
            break;
        }
        ready.await;
    }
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

/// Decodes take arguments and returns a reply, or an HTTP availability error.
async fn take_messages(inner: &Inner, args: Value) -> (StatusCode, Json<Value>) {
    match serde_json::from_value::<TakeConciergeMessages>(args) {
        Ok(args) => {
            let answer = take(inner, args).await;
            if inner.online.load(Ordering::Acquire) {
                ok(success(&answer))
            } else {
                (StatusCode::SERVICE_UNAVAILABLE, Json(Value::Null))
            }
        }
        Err(_) => ok(refused("invalid-args", "The take arguments are invalid.")),
    }
}

/// Records `args` acknowledgements in `inner` and returns messages, retaining them until acknowledged.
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
    let has_acks = !args.acks.is_empty();
    let acknowledged: HashSet<_> = args.acks.iter().map(|ack| ack.id.clone()).collect();
    inner.recorded.lock().unwrap().acks.extend(args.acks);
    if has_acks {
        loop {
            let ready = inner.ack_ready.notified();
            if !inner.ack_blocked.load(Ordering::Acquire) {
                break;
            }
            ready.await;
        }
    }
    inner
        .messages
        .lock()
        .unwrap()
        .retain(|message| !acknowledged.contains(&message.id));
    let notified = inner.ready.notified();
    if !has_acks && inner.messages.lock().unwrap().is_empty() {
        let _elapsed = timeout(wait, notified).await;
    }
    let messages = {
        inner
            .messages
            .lock()
            .unwrap()
            .iter()
            .take(TAKE_MAX)
            .cloned()
            .collect()
    };
    Taken {
        messages,
        confirming_tasks: inner.confirming_tasks.lock().unwrap().clone(),
    }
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

#[tokio::test]
async fn fake_reoffers_unacknowledged_messages() {
    let fake = FakeEnsemblr::start().await;
    let message = ConciergeMessage {
        id: "retry-1".into(),
        task: None,
        task_only: false,
        automatic: false,
        reason: "need_decision".into(),
        message: "hello".into(),
        sender: ensemblr_bridge::Sender {
            workspace_id: "ws-1".into(),
            workspace_name: "Workspace".into(),
            project_id: "p-1".into(),
            project_name: "Project".into(),
            session_id: None,
            session_title: None,
        },
    };
    fake.push(message.clone());
    let args = TakeConciergeMessages {
        wait_ms: Some(1_000),
        acks: Vec::new(),
    };
    assert_eq!(
        take(&fake.inner, args.clone()).await.messages.as_slice(),
        std::slice::from_ref(&message)
    );
    assert_eq!(take(&fake.inner, args).await.messages, [message]);
    let acknowledged = TakeConciergeMessages {
        wait_ms: Some(1_000),
        acks: vec![Ack {
            id: "retry-1".into(),
            delivered: true,
            reason: None,
        }],
    };
    assert_eq!(
        take(&fake.inner, acknowledged).await.messages,
        Vec::<ConciergeMessage>::new()
    );
}
