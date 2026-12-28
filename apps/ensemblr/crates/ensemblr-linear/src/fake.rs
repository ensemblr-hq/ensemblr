//! A fake Linear on `127.0.0.1:0` (Builder B): OAuth with PKCE that
//! signs straight in, refresh-token rotation with the 30-minute replay,
//! revocation, the GraphQL documents by operation name, per-organization
//! data, uploads behind the bearer token, failure knobs, and every request
//! recorded. The daemon's tests and the bench (Builder C) run it; nothing
//! here reaches the network.
//!
//! Step 0 freezes the constructor and the seeding the bench uses; B adds
//! the knobs (`fail`, the clock, `requests`) beside them.

mod graphql;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse as _, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use crate::Endpoints;

/// The OAuth client id the fake accepts.
pub const CLIENT_ID: &str = "ensemblr-fake-client";

/// How long Linear replays a used refresh token's answer.
const REPLAY: Duration = Duration::from_mins(30);

/// One organization's data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Organization {
    /// Linear's id of it.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its `urlKey`, the slug in its links.
    pub url_key: String,
    /// The user a sign-in into it is authorized as: id and name.
    pub viewer: (String, String),
    /// Its teams.
    pub teams: Vec<Team>,
    /// Its issues.
    pub issues: Vec<Issue>,
}

/// The organization `id` called `name`, whose one team `team` has the key
/// `ENG`, holding `issues`. Its viewer and URL key come from `id` and `name`.
/// Returns it.
#[must_use]
pub fn org(id: &str, name: &str, team: &str, issues: Vec<Issue>) -> Organization {
    Organization {
        id: id.to_owned(),
        name: name.to_owned(),
        url_key: name.to_lowercase(),
        viewer: (format!("{id}-viewer"), format!("{name} viewer")),
        teams: vec![Team {
            id: team.to_owned(),
            key: "ENG".to_owned(),
            name: "Engineering".to_owned(),
        }],
        issues,
    }
}

/// A team, with Linear's usual six states.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Team {
    /// Linear's id.
    pub id: String,
    /// Its key: `ENG`.
    pub key: String,
    /// Its name.
    pub name: String,
}

/// An issue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Issue {
    /// Linear's id.
    pub id: String,
    /// `ENG-1`.
    pub identifier: String,
    /// Its team's id.
    pub team_id: String,
    /// Its title.
    pub title: String,
    /// Its state's workflow type: `backlog`, `unstarted`, `started`,
    /// `completed`, `canceled` or `triage`.
    pub state_type: String,
    /// Its state's name, when it isn't the team's usual one for the type.
    pub state_name: Option<String>,
    /// The id and name of its project.
    pub project: Option<(String, String)>,
    /// 0 (none) to 4 (low), Linear's scale.
    pub priority: u8,
    /// RFC 3339.
    pub updated_at: String,
}

/// How an organization's requests fail, until healed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// GraphQL answers HTTP 500.
    Http500,
    /// The request bucket is exhausted and resets at `reset_at_ms`. The
    /// complexity bucket still has budget and resets later.
    RateLimited {
        /// When, ms since the epoch.
        reset_at_ms: i64,
    },
    /// Delta pages after the first have data and an uncoded GraphQL error.
    PartialDeltaAfterFirstPage,
    /// Delta requests carrying an after cursor are rejected as invalid.
    InvalidDeltaCursor,
    /// GraphQL refuses the token, and the refresh is `invalid_grant`.
    Auth,
}

/// One request the fake received.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    /// Its path: `/graphql`, `/oauth/token`, `/uploads/…`.
    pub path: String,
    /// A GraphQL request's `operationName`.
    pub operation: Option<String>,
    /// Whose token it carried: an organization's id.
    pub organization: Option<String>,
    /// A GraphQL request's variables.
    pub variables: Value,
}

/// The running fake. Dropping it stops it.
#[derive(Debug)]
pub struct FakeLinear {
    address: SocketAddr,
    world: Arc<Mutex<World>>,
    task: JoinHandle<()>,
}

impl Drop for FakeLinear {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// What the fake holds.
#[derive(Debug)]
struct World {
    orgs: Vec<graphql::Org>,
    next_org: Option<String>,
    codes: HashMap<String, Grant>,
    access: HashMap<String, (String, Duration)>,
    refresh: HashMap<String, Refresh>,
    failures: HashMap<String, Failure>,
    requests: Vec<Recorded>,
    uploads: HashMap<String, Vec<u8>>,
    started: Instant,
    clock: Duration,
    access_ttl: u64,
    refreshes: u32,
    minted: u64,
    refresh_pause: Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>)>,
}

#[derive(Debug)]
struct Grant {
    org: String,
    challenge: String,
    redirect_uri: String,
    used: bool,
}

#[derive(Debug)]
struct Refresh {
    org: String,
    /// When it was used, and what it answered then.
    used: Option<(Duration, Value)>,
}

type Fake = Arc<Mutex<World>>;

fn lock(world: &Mutex<World>) -> MutexGuard<'_, World> {
    world.lock().unwrap_or_else(PoisonError::into_inner)
}

impl World {
    fn now(&self) -> Duration {
        self.started.elapsed() + self.clock
    }

    /// New tokens for `org`: the token endpoint's answer.
    fn mint(&mut self, org: &str) -> Value {
        self.minted += 1;
        let access = format!("lin_oauth_access_{org}_{}", self.minted);
        let refresh = format!("lin_oauth_refresh_{org}_{}", self.minted);
        let expires = self.now() + Duration::from_secs(self.access_ttl);
        self.access
            .insert(access.clone(), (org.to_owned(), expires));
        self.refresh.insert(
            refresh.clone(),
            Refresh {
                org: org.to_owned(),
                used: None,
            },
        );
        json!({
            "access_token": access,
            "token_type": "Bearer",
            "expires_in": self.access_ttl,
            "scope": "read,write",
            "refresh_token": refresh,
        })
    }

    /// The organization whose live access token `headers` carry.
    fn bearer(&self, headers: &HeaderMap) -> Option<String> {
        let token = headers
            .get(header::AUTHORIZATION)?
            .to_str()
            .ok()?
            .strip_prefix("Bearer ")?;
        let (org, expires) = self.access.get(token)?;
        (*expires > self.now()).then(|| org.clone())
    }
}

impl FakeLinear {
    /// Starts it on a free loopback port, with no organization.
    ///
    /// # Errors
    ///
    /// When it can't listen.
    pub async fn start() -> std::io::Result<Self> {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let address = listener.local_addr()?;
        let world = Arc::new(Mutex::new(World {
            orgs: Vec::new(),
            next_org: None,
            codes: HashMap::new(),
            access: HashMap::new(),
            refresh: HashMap::new(),
            failures: HashMap::new(),
            requests: Vec::new(),
            uploads: HashMap::new(),
            started: Instant::now(),
            clock: Duration::ZERO,
            access_ttl: 86_400,
            refreshes: 0,
            minted: 0,
            refresh_pause: None,
        }));
        let router = Router::new()
            .route("/oauth/authorize", get(authorize))
            .route("/oauth/token", post(token))
            .route("/oauth/revoke", post(revoke))
            .route("/graphql", post(graphql::answer))
            .route("/uploads/{*path}", get(upload))
            .with_state(Arc::clone(&world));
        let task = tokio::spawn(async move {
            if let Err(error) = axum::serve(listener, router).await {
                tracing::warn!(%error, "the fake Linear stopped");
            }
        });
        Ok(Self {
            address,
            world,
            task,
        })
    }

    /// Where it answers: [`Endpoints::local`] at its address, with
    /// [`CLIENT_ID`].
    #[must_use]
    pub fn endpoints(&self) -> Endpoints {
        Endpoints::local(&format!("http://{}", self.address), CLIENT_ID)
    }

    /// Adds `organization`, or replaces the one with its id.
    pub fn seed(&self, organization: Organization) {
        let mut world = lock(&self.world);
        let org = graphql::Org::new(organization);
        world.orgs.retain(|held| held.data.id != org.data.id);
        world.orgs.push(org);
    }

    /// The organization the next sign-in authorizes into, by id: the
    /// browser's choice, played by the test.
    pub fn sign_in_to(&self, organization: &str) {
        lock(&self.world).next_org = Some(organization.to_owned());
    }

    /// Plays the browser: opens `authorize_url`, follows its redirect to
    /// the callback, and answers the callback's status.
    ///
    /// # Errors
    ///
    /// When the fake didn't redirect or the callback couldn't be reached.
    pub async fn browse(&self, authorize_url: &str) -> Result<u16, String> {
        let url = authorize_url.to_owned();
        tokio::task::spawn_blocking(move || {
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .http_status_as_error(false)
                .max_redirects(0)
                .build()
                .into();
            let answer = agent.get(&url).call().map_err(|error| error.to_string())?;
            let location = answer
                .headers()
                .get(header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| format!("no redirect: {}", answer.status()))?
                .to_owned();
            let callback = agent
                .get(&location)
                .header("Sec-Fetch-Mode", "navigate")
                .call()
                .map_err(|error| error.to_string())?;
            Ok(callback.status().as_u16())
        })
        .await
        .map_err(|error| error.to_string())?
    }

    /// Marks a seeded issue in `organization` archived. Its seeded timestamp
    /// is the time of the archive.
    pub fn archive(&self, organization: &str, id: &str) {
        if let Some(held) = lock(&self.world)
            .orgs
            .iter_mut()
            .find(|org| org.data.id == organization)
            .and_then(|org| org.issues.iter_mut().find(|held| held.data.id == id))
        {
            held.archived = true;
        }
    }

    /// Makes the seeded issue `id` a sub-issue of the issue `parent`, both
    /// by their ids.
    pub fn make_sub_issue(&self, id: &str, parent: &str) {
        if let Some(held) = lock(&self.world)
            .orgs
            .iter_mut()
            .flat_map(|org| org.issues.iter_mut())
            .find(|held| held.data.id == id)
        {
            held.parent = Some(parent.to_owned());
        }
    }

    /// Makes `organization`'s requests fail as `failure`.
    pub fn fail(&self, organization: &str, failure: Failure) {
        lock(&self.world)
            .failures
            .insert(organization.to_owned(), failure);
    }

    /// Ends `organization`'s failure.
    pub fn heal(&self, organization: &str) {
        lock(&self.world).failures.remove(organization);
    }

    /// Moves the fake's clock on: access tokens expire, replays run out.
    pub fn advance(&self, by: Duration) {
        lock(&self.world).clock += by;
    }

    /// Pauses the next refresh before it answers. Returns notifications for
    /// arrival and release, allowing a test to force a concurrent change.
    #[must_use]
    pub fn pause_refresh(&self) -> (Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>) {
        let arrived = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        lock(&self.world).refresh_pause = Some((Arc::clone(&arrived), Arc::clone(&release)));
        (arrived, release)
    }

    /// How many refresh tokens were used (replays not counted).
    #[must_use]
    pub fn refreshes(&self) -> u32 {
        lock(&self.world).refreshes
    }

    /// Every request so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<Recorded> {
        lock(&self.world).requests.clone()
    }

    /// Serves `bytes` at `/uploads/<path>` to a bearer of any live token.
    pub fn upload(&self, path: &str, bytes: Vec<u8>) {
        lock(&self.world).uploads.insert(path.to_owned(), bytes);
    }

    /// Gives issue `id` the Markdown description `markdown`.
    pub fn describe(&self, id: &str, markdown: &str) {
        let mut world = lock(&self.world);
        if let Some(issue) = world
            .orgs
            .iter_mut()
            .flat_map(|org| org.issues.iter_mut())
            .find(|issue| issue.data.id == id)
        {
            issue.description = Some(markdown.to_owned());
        }
    }

    /// Puts issue `id` in the project `project` called `name`, which its
    /// organization then lists. `updated_at` stays, as after an update of this
    /// app that starts asking for the project.
    pub fn put_in_project(&self, id: &str, project: &str, name: &str) {
        let mut world = lock(&self.world);
        let put = (project.to_owned(), name.to_owned());
        for org in &mut world.orgs {
            let Some(issue) = org.issues.iter_mut().find(|issue| issue.data.id == id) else {
                continue;
            };
            issue.data.project = Some(put.clone());
            if !org.projects.contains(&put) {
                org.projects.push(put.clone());
            }
        }
    }

    /// Gives issue `id` `count` more comments, `1` to `count` in order.
    pub fn comment_on(&self, id: &str, count: usize) {
        let mut world = lock(&self.world);
        if let Some(issue) = world
            .orgs
            .iter_mut()
            .flat_map(|org| org.issues.iter_mut())
            .find(|issue| issue.data.id == id)
        {
            let base = issue.comments.len();
            issue.comments.extend(
                (1..=count).map(|n| (format!("comment-{}", base + n), (base + n).to_string())),
            );
        }
    }

    /// Makes `organization`'s labels go on past the page `Metadata` reads.
    pub fn more_labels(&self, organization: &str) {
        let mut world = lock(&self.world);
        if let Some(org) = world
            .orgs
            .iter_mut()
            .find(|org| org.data.id == organization)
        {
            org.more_labels = true;
        }
    }

    /// Issue `id`'s state's workflow type now.
    #[must_use]
    pub fn state_of(&self, id: &str) -> Option<String> {
        lock(&self.world)
            .orgs
            .iter()
            .flat_map(|org| org.issues.iter())
            .find(|issue| issue.data.id == id)
            .map(|issue| issue.data.state_type.clone())
    }
}

fn status(status: StatusCode, body: Value) -> Response {
    (status, axum::Json(body)).into_response()
}

fn refused(error: &str) -> Response {
    status(StatusCode::BAD_REQUEST, json!({ "error": error }))
}

async fn authorize(
    State(fake): State<Fake>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let get = |key: &str| query.get(key).cloned().unwrap_or_default();
    if get("client_id") != CLIENT_ID || get("code_challenge_method") != "S256" {
        return refused("invalid_request");
    }
    let mut world = lock(&fake);
    let Some(org) = world
        .next_org
        .take()
        .or_else(|| world.orgs.first().map(|org| org.data.id.clone()))
    else {
        return refused("access_denied");
    };
    world.minted += 1;
    let code = format!("code-{}", world.minted);
    let redirect_uri = get("redirect_uri");
    world.codes.insert(
        code.clone(),
        Grant {
            org,
            challenge: get("code_challenge"),
            redirect_uri: redirect_uri.clone(),
            used: false,
        },
    );
    let back = form_urlencoded::Serializer::new(String::new())
        .append_pair("code", &code)
        .append_pair("state", &get("state"))
        .finish();
    (
        StatusCode::FOUND,
        [(header::LOCATION, format!("{redirect_uri}?{back}"))],
    )
        .into_response()
}

fn form(body: &[u8]) -> HashMap<String, String> {
    form_urlencoded::parse(body).into_owned().collect()
}

/// Answers the OAuth `body` against `fake`, pausing a refresh when requested.
/// Returns the token pair or OAuth refusal as an HTTP response.
async fn token(State(fake): State<Fake>, body: Bytes) -> Response {
    let form = form(&body);
    let get = |key: &str| form.get(key).cloned().unwrap_or_default();
    let pause = if get("grant_type") == "refresh_token" {
        lock(&fake).refresh_pause.take()
    } else {
        None
    };
    if let Some((arrived, release)) = pause {
        arrived.notify_one();
        release.notified().await;
    }
    let mut world = lock(&fake);
    world.requests.push(Recorded {
        path: "/oauth/token".to_owned(),
        operation: Some(get("grant_type")),
        organization: None,
        variables: Value::Null,
    });
    if get("client_id") != CLIENT_ID {
        return refused("invalid_client");
    }
    match get("grant_type").as_str() {
        "authorization_code" => {
            let code = get("code");
            let Some(grant) = world.codes.get_mut(&code) else {
                return refused("invalid_grant");
            };
            let verified = crate::pkce::challenge(&get("code_verifier")) == grant.challenge;
            if grant.used || grant.redirect_uri != get("redirect_uri") || !verified {
                return refused("invalid_grant");
            }
            grant.used = true;
            let org = grant.org.clone();
            status(StatusCode::OK, world.mint(&org))
        }
        "refresh_token" => refresh(&mut world, &get("refresh_token")),
        _ => refused("unsupported_grant_type"),
    }
}

fn refresh(world: &mut World, token: &str) -> Response {
    let now = world.now();
    let Some(held) = world.refresh.get(token) else {
        return refused("invalid_grant");
    };
    if world.failures.get(&held.org) == Some(&Failure::Auth) {
        return refused("invalid_grant");
    }
    if let Some((at, answer)) = &held.used {
        return if now.saturating_sub(*at) <= REPLAY {
            status(StatusCode::OK, answer.clone())
        } else {
            refused("invalid_grant")
        };
    }
    let org = held.org.clone();
    world.refreshes += 1;
    let answer = world.mint(&org);
    if let Some(held) = world.refresh.get_mut(token) {
        held.used = Some((now, answer.clone()));
    }
    status(StatusCode::OK, answer)
}

async fn revoke(State(fake): State<Fake>, body: Bytes) -> Response {
    let form = form(&body);
    let mut world = lock(&fake);
    let token = form.get("token").cloned().unwrap_or_default();
    let org = world.access.remove(&token).map(|(org, _)| org);
    world.requests.push(Recorded {
        path: "/oauth/revoke".to_owned(),
        operation: None,
        organization: org,
        variables: Value::Null,
    });
    StatusCode::OK.into_response()
}

async fn upload(State(fake): State<Fake>, headers: HeaderMap, uri: Uri) -> Response {
    let mut world = lock(&fake);
    let org = world.bearer(&headers);
    let path = uri.path().trim_start_matches("/uploads/").to_owned();
    world.requests.push(Recorded {
        path: uri.path().to_owned(),
        operation: None,
        organization: org.clone(),
        variables: Value::Null,
    });
    if org.is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match world.uploads.get(&path) {
        Some(bytes) => (StatusCode::OK, bytes.clone()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests;
