//! In-process REST test server, with controllable failures and clock.
mod contract;
mod rest;

use crate::{Endpoints, model::Organization, spec::REQUIRED};
use axum::{
    Router,
    body::to_bytes,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
/// Injected server failure.
#[derive(Debug, Clone, Copy)]
pub enum Failure {
    Unauthorized,
    Unreachable,
    RateLimited,
    /// A single short backoff, then normal replies.
    RateLimitedOnce,
}
#[derive(Debug, Default)]
struct Data {
    organizations: Vec<Organization>,
    resources: HashMap<String, Value>,
    requests: Vec<String>,
    failure: Option<Failure>,
    dropped: Vec<String>,
    now: u64,
    last: u64,
    count: u32,
    window: u64,
    limit: Option<u32>,
    headerless: bool,
    expired: bool,
    expected_bearer: Option<String>,
    assets: HashMap<String, Vec<u8>>,
    clients: HashMap<String, Vec<String>>,
    codes: HashMap<String, (String, String, String)>,
}
/// The fake's clock at zero, in epoch seconds: years behind any host's, so
/// a client that reads it against its own clock is caught.
const EPOCH: u64 = 1_000_000_000;
/// How long a key's rate window lasts, in seconds.
const WINDOW: u64 = 60;
/// Kaneo's default requests per window.
const LIMIT: u32 = 100;
/// The token the fake's sign-in issues; like a browser session's, it is never counted.
const SESSION: &[u8] = b"Bearer fake-session";

/// A live fake with isolated mutable fixture state.
#[derive(Debug)]
pub struct FakeKaneo {
    pub endpoints: Endpoints,
    data: Arc<Mutex<Data>>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for FakeKaneo {
    /// Stops the listener when its fixture is dropped.
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl FakeKaneo {
    /// Starts a loopback listener in the current runtime.
    /// # Errors
    /// Returns an I/O error if the listener cannot bind.
    pub async fn start() -> std::io::Result<Self> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let endpoints = Endpoints::local(&format!("http://{}", listener.local_addr()?))
            .map_err(std::io::Error::other)?;
        let data = Arc::new(Mutex::new(Data::default()));
        let router = Router::new().fallback(serve).with_state(Arc::clone(&data));
        let task = tokio::spawn(async move {
            let _result = axum::serve(listener, router).await;
        });
        Ok(Self {
            endpoints,
            data,
            task,
        })
    }
    /// Requires the synthetic fixture `token` for authenticated requests, returning no value.
    pub fn expect_bearer(&self, token: &str) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .expected_bearer = Some(format!("Bearer {token}"));
    }
    /// Adds an organization returned by the workspace list.
    pub fn seed(&self, organization: Organization) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .organizations
            .push(organization);
    }
    /// Selects the signed-in user response.
    pub fn sign_in_to(&self, user: Value) {
        self.set("/user/me", user);
    }
    /// Seeds binary asset `bytes` under the supplied resource `id`.
    pub fn asset(&self, id: &str, bytes: Vec<u8>) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .assets
            .insert(format!("/asset/{id}"), bytes);
    }
    /// Seeds a REST response at a relative API path.
    pub fn set(&self, path: &str, value: Value) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .resources
            .insert(path.into(), value);
    }
    /// Reads safe request method/path records, never bearer headers or bodies.
    #[must_use]
    pub fn requests(&self) -> Vec<String> {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .requests
            .clone()
    }
    /// Installs a typed server failure.
    pub fn fail(&self, failure: Failure) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .failure = Some(failure);
    }
    /// Clears the injected failure.
    pub fn heal(&self) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .failure = None;
    }
    /// Sets the requests a key may spend per window.
    pub fn rate_limit(&self, limit: u32) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .limit = Some(limit);
    }
    /// Spends `calls` of the current window, as another client of the same key would.
    pub fn spend(&self, calls: u32) {
        let mut d = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        roll(&mut d);
        d.count = d.count.saturating_add(calls);
    }
    /// Behaves as the floor release does: no rate headers, and a window that
    /// slides from the last request.
    pub fn without_rate_headers(&self) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .headerless = true;
    }
    /// Advances the fake's rate-limit clock by `duration`.
    pub fn advance(&self, duration: Duration) {
        self.data.lock().unwrap_or_else(PoisonError::into_inner).now += duration.as_secs();
    }
    /// Removes an operation from the published spec.
    pub fn drop_operation(&self, method: &str, path: &str) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dropped
            .push(format!("{method} {path}"));
    }
    /// Restores `method` at `path` in the published spec, returning no value.
    pub fn restore_operation(&self, method: &str, path: &str) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dropped
            .retain(|op| op != &format!("{method} {path}"));
    }
    /// Invalidates all bearer credentials.
    pub fn expire_tokens(&self) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .expired = true;
    }
    /// Replaces the task's separately fetched description.
    pub fn describe(&self, id: &str, description: &str) {
        self.set(
            &format!("/task/{id}/description"),
            json!({"content":description,"version":"1","nextOffset":null}),
        );
    }
    /// Adds a comment fixture to a task's comment list.
    pub fn comment_on(&self, id: &str, comment: Value) {
        let mut d = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        let list = d
            .resources
            .entry(format!("/comment/{id}"))
            .or_insert_with(|| json!([]));
        if let Some(list) = list.as_array_mut() {
            list.push(comment);
        }
    }
    /// Returns the current task column slug, if seeded.
    #[must_use]
    pub fn column_of(&self, id: &str) -> Option<String> {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .resources
            .get(&format!("/task/{id}"))
            .and_then(|v| v["status"].as_str())
            .map(str::to_owned)
    }
    /// Moves a seeded task into the archived bucket.
    pub fn archive(&self, id: &str) {
        let mut d = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(task) = d.resources.get_mut(&format!("/task/{id}")) {
            task["status"] = json!("archived");
        }
    }
    /// Simulates browser navigation to the authorization endpoint.
    /// # Errors
    /// Returns transport or malformed URL errors.
    pub fn browse(&self, authorize_url: &str) -> Result<String, crate::KaneoError> {
        authorize(
            &mut self.data.lock().unwrap_or_else(PoisonError::into_inner),
            authorize_url,
        )
    }
}
/// Answers `request` against fixture `data`, returning a bounded response and recording only method and path.
async fn serve(State(data): State<Arc<Mutex<Data>>>, request: Request) -> Response {
    let method = request.method().to_string();
    let path = request
        .uri()
        .path_and_query()
        .map_or("/", |v| v.as_str())
        .trim_start_matches("/api")
        .to_owned();
    let authorization = request.headers().get("authorization").cloned();
    let bearer = request
        .headers()
        .get("authorization")
        .is_some_and(|v| v.as_bytes().starts_with(b"Bearer "));
    let form = request
        .headers()
        .get("content-type")
        .is_some_and(|v| v == "application/x-www-form-urlencoded");
    let body = to_bytes(request.into_body(), 1024 * 1024)
        .await
        .ok()
        .and_then(|b| {
            if form {
                Some(Value::Object(
                    form_urlencoded::parse(&b)
                        .map(|(k, v)| (k.into_owned(), Value::String(v.into_owned())))
                        .collect(),
                ))
            } else {
                serde_json::from_slice::<Value>(&b).ok()
            }
        });
    let mut d = data.lock().unwrap_or_else(PoisonError::into_inner);
    d.requests.push(format!("{method} {path}"));
    if path.starts_with("/mcp/authorize?") {
        return match authorize(&mut d, &format!("http://fake{path}")) {
            Ok(redirect) => (StatusCode::FOUND, [("Location", redirect)]).into_response(),
            Err(_) => StatusCode::BAD_REQUEST.into_response(),
        };
    }
    let bearer = bearer
        && d.expected_bearer.as_ref().is_none_or(|expected| {
            authorization
                .as_ref()
                .is_some_and(|actual| actual.as_bytes() == expected.as_bytes())
        });
    let public = path.starts_with("/mcp/") || matches!(path.as_str(), "/openapi" | "/config");
    let session = authorization
        .as_ref()
        .is_some_and(|actual| actual.as_bytes() == SESSION);
    let (status, value) = if !bearer && !public {
        (
            StatusCode::UNAUTHORIZED,
            json!({"message":"missing credential","code":"UNAUTHORIZED"}),
        )
    } else {
        route(&mut d, &method, &path, body, session)
    };
    let short_retry = value["code"] == "SHORT_RATE_LIMIT";
    let mut response = if status == StatusCode::OK && path.starts_with("/asset/") {
        let bytes = d.assets.get(&path).cloned().unwrap_or_default();
        (
            status,
            [("Content-Type", "application/octet-stream")],
            bytes,
        )
            .into_response()
    } else {
        (status, axum::Json(value)).into_response()
    };
    if bearer && !public && !session && !d.headerless {
        rate_headers(&d, response.headers_mut());
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        let wait = if short_retry { 1 } else { backoff(&d) };
        response
            .headers_mut()
            .insert("Retry-After", axum::http::HeaderValue::from(wait));
    }
    response
}
/// Writes `d`'s window into `headers` as Kaneo does for a key: the limit,
/// what is left, when it resets and the answer's own `Date`.
fn rate_headers(d: &Data, headers: &mut axum::http::HeaderMap) {
    let limit = d.limit.unwrap_or(LIMIT);
    let date = i64::try_from(EPOCH + d.now)
        .ok()
        .and_then(|at| chrono::DateTime::from_timestamp(at, 0))
        .map(|at| at.format("%a, %d %b %Y %H:%M:%S GMT").to_string());
    for (name, value) in [
        ("X-RateLimit-Limit", Some(limit.to_string())),
        (
            "X-RateLimit-Remaining",
            Some(limit.saturating_sub(d.count).to_string()),
        ),
        (
            "X-RateLimit-Reset",
            Some((EPOCH + d.window + WINDOW).to_string()),
        ),
        ("Date", date),
    ] {
        if let Some(Ok(value)) = value.map(|value| value.parse()) {
            headers.insert(name, value);
        }
    }
}
/// Returns the `Retry-After` seconds of a refusal: what is left of `d`'s
/// spent window, else a whole window.
fn backoff(d: &Data) -> u64 {
    if d.count >= d.limit.unwrap_or(LIMIT) {
        (d.window + WINDOW).saturating_sub(d.now).max(1)
    } else {
        WINDOW
    }
}
/// Starts a new window in `d` when the last one ended: fixed from its first
/// request, or, without rate headers, sliding from the last one.
fn roll(d: &mut Data) {
    let since = if d.headerless { d.last } else { d.window };
    if d.count == 0 || d.now.saturating_sub(since) >= WINDOW {
        d.count = 0;
        d.window = d.now;
    }
    d.last = d.now;
}
/// Applies clock and resource state in `d` to `method`, `path` and JSON `body`,
/// counting it unless it is a `session`'s; returns status and JSON.
fn route(
    d: &mut Data,
    method: &str,
    path: &str,
    body: Option<Value>,
    session: bool,
) -> (StatusCode, Value) {
    if path == "/openapi" {
        if let Some(document) = d.resources.get(path).filter(|v| !v.is_null()) {
            return (StatusCode::OK, document.clone());
        }
        let mut paths = json!({});
        for op in REQUIRED {
            if !d.dropped.contains(&format!("{} {}", op.method, op.path)) {
                paths[op.path][op.method.to_ascii_lowercase()] = json!({});
            }
        }
        return (StatusCode::OK, json!({"paths":paths}));
    }
    if path == "/config" {
        let config = d.resources.get(path).cloned();
        return (StatusCode::OK, config.unwrap_or_else(|| json!({})));
    }
    if path.starts_with("/mcp/") {
        return oauth_route(d, path, body);
    }
    if let Some(refused) = refusal(d, session) {
        return refused;
    }
    if !contract::valid(method, path, body.as_ref()) {
        return (
            StatusCode::BAD_REQUEST,
            json!({"message":"validation failed","code":"VALIDATION"}),
        );
    }
    if d.assets.contains_key(path) {
        return (StatusCode::OK, Value::Null);
    }
    if path == "/workspace" {
        return (StatusCode::OK, organizations(d));
    }
    if path.starts_with("/task/by-ticket-id/") {
        return ticket(d, path);
    }
    if matches!(method, "GET" | "PATCH")
        && let Some(old) = d.resources.get(path).cloned()
    {
        return stored(d, method, path, old, body);
    }
    rest::serve(d, method, path, body)
}

/// Returns the answer `d` refuses a request with, counting an admitted one
/// against the window unless it is a `session`'s.
fn refusal(d: &mut Data, session: bool) -> Option<(StatusCode, Value)> {
    if d.expired || matches!(d.failure, Some(Failure::Unauthorized)) {
        return Some((
            StatusCode::UNAUTHORIZED,
            json!({"message":"refused","code":"UNAUTHORIZED"}),
        ));
    }
    if matches!(d.failure, Some(Failure::Unreachable)) {
        return Some((
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"message":"offline","code":"UNAVAILABLE"}),
        ));
    }
    roll(d);
    if let Some(response) = short_rate_limit(d) {
        return Some(response);
    }
    let spent = !session && d.count >= d.limit.unwrap_or(LIMIT);
    if spent || matches!(d.failure, Some(Failure::RateLimited)) {
        return Some((
            StatusCode::TOO_MANY_REQUESTS,
            json!({"message":"slow down","code":"RATE_LIMITED"}),
        ));
    }
    if !session {
        d.count += 1;
    }
    None
}

/// Returns the resource `old` kept in `d` at `path`, merging `body` into it on a `PATCH` `method`.
fn stored(
    d: &mut Data,
    method: &str,
    path: &str,
    old: Value,
    body: Option<Value>,
) -> (StatusCode, Value) {
    if method != "PATCH" {
        return (StatusCode::OK, old);
    }
    let mut updated = old;
    if let (Some(target), Some(fields)) = (
        updated.as_object_mut(),
        body.and_then(|v| v.as_object().cloned()),
    ) {
        target.extend(fields);
    }
    d.resources.insert(path.into(), updated.clone());
    (StatusCode::OK, updated)
}

/// Applies dynamic public-client registration and one-time PKCE exchange.
fn oauth_route(d: &mut Data, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    if path == "/mcp/register" {
        let Some(body) = body else {
            return (StatusCode::BAD_REQUEST, json!({"code":"INVALID"}));
        };
        let uris: Vec<String> = body["redirect_uris"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        if body["token_endpoint_auth_method"] != "none" || uris.is_empty() {
            return (StatusCode::BAD_REQUEST, json!({"code":"INVALID"}));
        }
        d.clients.insert("fake-client".into(), uris);
        return (StatusCode::OK, json!({"client_id":"fake-client"}));
    }
    if path == "/mcp/token" {
        let body = body.unwrap_or(Value::Null);
        let code = body["code"].as_str().unwrap_or_default();
        if let Some((client, redirect, challenge)) = d.codes.remove(code)
            && body["client_id"] == client
            && body["redirect_uri"] == redirect
            && body["code_verifier"]
                .as_str()
                .is_some_and(|v| crate::pkce::challenge(v) == challenge)
        {
            return (
                StatusCode::OK,
                json!({"access_token":"fake-session","expires_in":2_592_000}),
            );
        }
        return (
            StatusCode::UNAUTHORIZED,
            json!({"message":"invalid grant","code":"INVALID_GRANT"}),
        );
    }
    (
        StatusCode::NOT_FOUND,
        json!({"message":"not found","code":"NOT_FOUND"}),
    )
}

/// Validates the public client redirect and stores one S256 authorization grant.
/// Returns the redirect URI containing state and code, or a safe refusal.
/// # Errors
/// Returns `Address`, `Malformed` or `Unauthorized` for invalid authorization inputs.
fn authorize(d: &mut Data, authorize_url: &str) -> Result<String, crate::KaneoError> {
    let url = url::Url::parse(authorize_url).map_err(|_| crate::KaneoError::Address)?;
    let pairs: HashMap<_, _> = url.query_pairs().into_owned().collect();
    let mut redirect = url::Url::parse(
        pairs
            .get("redirect_uri")
            .ok_or(crate::KaneoError::Malformed)?,
    )
    .map_err(|_| crate::KaneoError::Address)?;
    redirect
        .query_pairs_mut()
        .append_pair(
            "state",
            pairs.get("state").ok_or(crate::KaneoError::Malformed)?,
        )
        .append_pair("code", "fake-code");
    let client = pairs.get("client_id").ok_or(crate::KaneoError::Malformed)?;
    let redirect_uri = pairs
        .get("redirect_uri")
        .ok_or(crate::KaneoError::Malformed)?;
    let challenge = pairs
        .get("code_challenge")
        .ok_or(crate::KaneoError::Malformed)?;
    if !d
        .clients
        .get(client)
        .is_some_and(|uris| uris.contains(redirect_uri))
        || pairs.get("code_challenge_method").map(String::as_str) != Some("S256")
    {
        return Err(crate::KaneoError::Unauthorized);
    }
    d.codes.insert(
        "fake-code".into(),
        (client.clone(), redirect_uri.clone(), challenge.clone()),
    );
    Ok(redirect.into())
}

/// Consumes `d`'s one-shot backoff and returns its response, or no injected response.
fn short_rate_limit(d: &mut Data) -> Option<(StatusCode, Value)> {
    if matches!(d.failure, Some(Failure::RateLimitedOnce)) {
        d.failure = None;
        Some((
            StatusCode::TOO_MANY_REQUESTS,
            json!({"message":"retry shortly","code":"SHORT_RATE_LIMIT"}),
        ))
    } else {
        None
    }
}

/// Returns the overridden workspace response or the organizations seeded in `data`.
fn organizations(data: &Data) -> Value {
    data.resources
        .get("/workspace")
        .cloned()
        .unwrap_or_else(|| json!(data.organizations))
}

/// Resolves ticket request `path` against `d`, returning one scoped task or a typed HTTP refusal.
fn ticket(d: &Data, path: &str) -> (StatusCode, Value) {
    let url = url::Url::parse(&format!("http://fake{path}")).ok();
    let ticket = path
        .trim_start_matches("/task/by-ticket-id/")
        .split('?')
        .next()
        .unwrap_or_default();
    let slug = url.as_ref().and_then(|u| {
        u.query_pairs()
            .find(|(k, _)| k == "workspaceSlug")
            .map(|(_, v)| v.into_owned())
    });
    let found: Vec<_> = d
        .resources
        .iter()
        .filter(|(k, _)| k.starts_with("/task/") && !k.contains("/description"))
        .filter_map(|(_, v)| {
            let key = v.get("ticketId")?.as_str()?;
            (key.eq_ignore_ascii_case(ticket)
                && slug.as_ref().is_none_or(|s| v["workspaceSlug"] == *s))
            .then(|| v.clone())
        })
        .collect();
    match found.as_slice() {
        [one] => (StatusCode::OK, one.clone()),
        [] => (
            StatusCode::NOT_FOUND,
            json!({"message":"not found","code":"NOT_FOUND"}),
        ),
        _ => (
            StatusCode::CONFLICT,
            json!({"message":"workspaceSlug required","code":"AMBIGUOUS"}),
        ),
    }
}
