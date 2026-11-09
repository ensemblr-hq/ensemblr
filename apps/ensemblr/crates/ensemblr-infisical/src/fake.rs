//! A fake Infisical on `127.0.0.1:0` (Builder A): Universal Auth login,
//! the projects with their environments inline, `/api/v4/secrets` (and,
//! as an older instance has them, `/api/v1/workspace` and
//! `/api/v3/secrets/raw`, which 404 unless switched on), imports answered
//! as Infisical's documented defaults have them, and the knobs `down`,
//! `stall_body`, `rotate` and `reject_login`. The daemon's tests
//! and the bench (Builder C) run it; nothing here reaches the network.
//!
//! It records each request's method and path, never a body or a header,
//! so a test can say which instance was asked at all.

use std::collections::{BTreeMap, HashMap};
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Json, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use futures_util::StreamExt as _;
use serde_json::{Value, json};
use tokio::task::JoinHandle;

/// One project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Project {
    /// Infisical's id of it.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its environments' slugs: `dev`, `prod`.
    pub environments: Vec<String>,
}

/// The running fake. Dropping it stops it.
#[derive(Debug)]
pub struct FakeInfisical {
    url: String,
    state: Arc<Mutex<Fake>>,
    server: Mutex<Option<JoinHandle<()>>>,
}

/// What it holds.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a fake's knobs, each on or off"
)]
struct Fake {
    /// Client id → client secret.
    identities: HashMap<String, String>,
    projects: Vec<Project>,
    /// (project, environment, path) → name → value.
    secrets: BTreeMap<(String, String, String), BTreeMap<String, String>>,
    /// (project, environment, path) → what that folder imports, by name.
    imports: BTreeMap<(String, String, String), BTreeMap<String, String>>,
    /// Projects of another kind than Secrets Management, by id → kind.
    kinds: HashMap<String, String>,
    /// The access tokens handed out and still good.
    tokens: Vec<String>,
    issued: u64,
    requests: Vec<String>,
    logins: u32,
    down: bool,
    stalled: bool,
    rejecting: bool,
    legacy: bool,
}

impl Drop for FakeInfisical {
    fn drop(&mut self) {
        if let Some(server) = lock(&self.server).take() {
            server.abort();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FakeInfisical {
    /// Starts it on a free loopback port, with no identity and no project.
    ///
    /// # Errors
    ///
    /// When it can't listen.
    pub async fn start() -> std::io::Result<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}", listener.local_addr()?);
        let state = Arc::new(Mutex::new(Fake::default()));
        let router = Router::new()
            .route("/api/v1/auth/universal-auth/login", post(login))
            .route("/api/v1/projects", get(projects))
            .route("/api/v1/workspace", get(workspaces))
            .route("/api/v4/secrets", get(secrets_v4))
            .route("/api/v3/secrets/raw", get(secrets_v3))
            .with_state(Arc::clone(&state));
        let server = tokio::spawn(async move {
            drop(axum::serve(listener, router).await);
        });
        Ok(Self {
            url,
            state,
            server: Mutex::new(Some(server)),
        })
    }

    /// Its address, `http://127.0.0.1:<port>`: a Machine Identity's
    /// instance URL.
    #[must_use]
    pub fn url(&self) -> String {
        self.url.clone()
    }

    /// Accepts the Machine Identity `client_id` with `client_secret`; it
    /// reaches every project.
    pub fn identity(&self, client_id: &str, client_secret: &str) {
        lock(&self.state)
            .identities
            .insert(client_id.to_owned(), client_secret.to_owned());
    }

    /// Adds `project` with the secrets `values` at `path` of its
    /// `environment`.
    pub fn seed(&self, project: Project, environment: &str, path: &str, values: &[(&str, &str)]) {
        let mut fake = lock(&self.state);
        let scope = (project.id.clone(), environment.to_owned(), path.to_owned());
        let held = fake.secrets.entry(scope).or_default();
        for (name, value) in values {
            held.insert((*name).to_owned(), (*value).to_owned());
        }
        if !fake.projects.iter().any(|known| known.id == project.id) {
            fake.projects.push(project);
        }
    }

    /// Makes `path` of `project`'s `environment` import `values`: they come
    /// back in the answer's `imports` when its query asks for them.
    pub fn import(&self, project: &str, environment: &str, path: &str, values: &[(&str, &str)]) {
        let scope = (project.to_owned(), environment.to_owned(), path.to_owned());
        let mut fake = lock(&self.state);
        let held = fake.imports.entry(scope).or_default();
        for (name, value) in values {
            held.insert((*name).to_owned(), (*value).to_owned());
        }
    }

    /// Adds `project` as a project of `kind` (`kms`, `cert-manager`), which
    /// holds no secrets.
    pub fn other_kind(&self, project: Project, kind: &str) {
        let mut fake = lock(&self.state);
        fake.kinds.insert(project.id.clone(), kind.to_owned());
        fake.projects.push(project);
    }

    /// Stops answering: new connections are refused, open ones get 503.
    pub fn down(&self) {
        lock(&self.state).down = true;
        if let Some(server) = lock(&self.server).take() {
            server.abort();
        }
    }

    /// Answers secrets with the start of a body, then nothing, ever.
    pub fn stall_body(&self) {
        lock(&self.state).stalled = true;
    }

    /// Gives `name` the value `value` wherever it is.
    pub fn rotate(&self, name: &str, value: &str) {
        for values in lock(&self.state).secrets.values_mut() {
            if let Some(held) = values.get_mut(name) {
                value.clone_into(held);
            }
        }
    }

    /// Refuses every login from now on.
    pub fn reject_login(&self) {
        lock(&self.state).rejecting = true;
    }

    /// Forgets every access token handed out, as their expiry would.
    pub fn expire_tokens(&self) {
        lock(&self.state).tokens.clear();
    }

    /// Answers `/api/v1/projects` and `/api/v4/secrets` with 404, and
    /// `/api/v1/workspace` and `/api/v3/secrets/raw` instead, as an older
    /// self-hosted instance does.
    pub fn legacy(&self) {
        lock(&self.state).legacy = true;
    }

    /// Every request so far, `METHOD /path`, oldest first.
    #[must_use]
    pub fn requests(&self) -> Vec<String> {
        lock(&self.state).requests.clone()
    }

    /// How many logins it accepted.
    #[must_use]
    pub fn logins(&self) -> u32 {
        lock(&self.state).logins
    }
}

type Shared = State<Arc<Mutex<Fake>>>;

fn refuse(status: StatusCode) -> Response {
    (
        status,
        Json(json!({"message": "refused", "statusCode": status.as_u16()})),
    )
        .into_response()
}

/// Records the request; the refusal when the fake is down.
fn arrive(fake: &mut Fake, what: &str) -> Option<Response> {
    fake.requests.push(what.to_owned());
    fake.down.then(|| refuse(StatusCode::SERVICE_UNAVAILABLE))
}

/// Whether `headers` carry a token the fake handed out.
fn authorized(fake: &Fake, headers: &HeaderMap) -> bool {
    headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|token| fake.tokens.iter().any(|known| known == token))
}

async fn login(State(state): Shared, Json(body): Json<Value>) -> Response {
    let mut fake = lock(&state);
    if let Some(refused) = arrive(&mut fake, "POST /api/v1/auth/universal-auth/login") {
        return refused;
    }
    let id = body["clientId"].as_str().unwrap_or_default();
    let secret = body["clientSecret"].as_str().unwrap_or_default();
    let known = fake.identities.get(id).is_some_and(|held| held == secret);
    if fake.rejecting || !known {
        return refuse(StatusCode::UNAUTHORIZED);
    }
    fake.issued += 1;
    fake.logins += 1;
    let token = format!("fake-infisical-token-{}", fake.issued);
    fake.tokens.push(token.clone());
    Json(json!({
        "accessToken": token,
        "expiresIn": 7200,
        "accessTokenMaxTTL": 7200,
        "tokenType": "Bearer",
    }))
    .into_response()
}

async fn projects(State(state): Shared, headers: HeaderMap) -> Response {
    listed(&state, &headers, "GET /api/v1/projects", false)
}

async fn workspaces(State(state): Shared, headers: HeaderMap) -> Response {
    listed(&state, &headers, "GET /api/v1/workspace", true)
}

/// The projects, as today's route (`projects`, each with its `type`) or an
/// older instance's (`workspaces`, no kinds) answers them.
fn listed(state: &Mutex<Fake>, headers: &HeaderMap, what: &str, legacy: bool) -> Response {
    let mut fake = lock(state);
    if let Some(refused) = arrive(&mut fake, what) {
        return refused;
    }
    if fake.legacy != legacy {
        return refuse(StatusCode::NOT_FOUND);
    }
    if !authorized(&fake, headers) {
        return refuse(StatusCode::UNAUTHORIZED);
    }
    let projects: Vec<Value> = fake
        .projects
        .iter()
        .map(|project| {
            let environments: Vec<Value> = project
                .environments
                .iter()
                .map(|slug| json!({"slug": slug, "name": slug.to_uppercase()}))
                .collect();
            let kind = fake
                .kinds
                .get(&project.id)
                .map_or("secret-manager", String::as_str);
            let mut listed =
                json!({"id": project.id, "name": project.name, "environments": environments});
            if !legacy {
                listed["type"] = json!(kind);
            }
            listed
        })
        .collect();
    let key = if legacy { "workspaces" } else { "projects" };
    Json(json!({ key: projects })).into_response()
}

async fn secrets_v4(
    State(state): Shared,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    secrets(
        &state,
        &headers,
        &query,
        "GET /api/v4/secrets",
        ("projectId", "includeImports"),
        false,
    )
}

async fn secrets_v3(
    State(state): Shared,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    secrets(
        &state,
        &headers,
        &query,
        "GET /api/v3/secrets/raw",
        ("workspaceId", "include_imports"),
        true,
    )
}

fn secrets(
    state: &Mutex<Fake>,
    headers: &HeaderMap,
    query: &HashMap<String, String>,
    what: &str,
    (project, imports): (&str, &str),
    legacy: bool,
) -> Response {
    let mut fake = lock(state);
    if let Some(refused) = arrive(&mut fake, what) {
        return refused;
    }
    if fake.legacy != legacy {
        return refuse(StatusCode::NOT_FOUND);
    }
    if !authorized(&fake, headers) {
        return refuse(StatusCode::UNAUTHORIZED);
    }
    if fake.stalled {
        let start = futures_util::stream::iter([Ok::<_, Infallible>(Bytes::from_static(
            b"{\"secrets\": [",
        ))]);
        return (
            [("content-type", "application/json")],
            Body::from_stream(start.chain(futures_util::stream::pending())),
        )
            .into_response();
    }
    let field = |name: &str| query.get(name).cloned().unwrap_or_default();
    let (project, environment) = (field(project), field("environment"));
    // Infisical's defaults: v4 includes imports, v3 leaves them out.
    let with_imports = query.get(imports).map_or(!legacy, |value| value == "true");
    let path = query
        .get("secretPath")
        .cloned()
        .unwrap_or_else(|| "/".to_owned());
    let recursive = query.get("recursive").is_some_and(|value| value == "true");
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    for ((held_project, held_environment, held_path), values) in &fake.secrets {
        let under = if recursive {
            held_path.starts_with(path.trim_end_matches('/'))
        } else {
            *held_path == path
        };
        if *held_project == project && *held_environment == environment && under {
            found.extend(
                values
                    .iter()
                    .map(|(name, value)| (name.clone(), value.clone())),
            );
        }
    }
    let shown = |values: &BTreeMap<String, String>| -> Vec<Value> {
        values
            .iter()
            .map(|(name, value)| {
                json!({"secretKey": name, "secretValue": value, "secretValueHidden": false, "type": "shared"})
            })
            .collect()
    };
    let imported: Vec<Value> = fake
        .imports
        .get(&(project, environment.clone(), path))
        .filter(|_| with_imports)
        .map(|values| {
            vec![json!({"secretPath": "/imported", "environment": environment, "secrets": shown(values)})]
        })
        .unwrap_or_default();
    Json(json!({"secrets": shown(&found), "imports": imported})).into_response()
}
