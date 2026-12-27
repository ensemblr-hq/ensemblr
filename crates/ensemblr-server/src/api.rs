//! The HTTP API under `/v1/`, as `ensemblr_sync::wire` describes it.

mod account;
mod blobs;
mod events;
pub(crate) mod extract;
mod published;
mod push;
mod runs;
mod sharing;
pub(crate) mod sign_in;
mod tasks;
mod turns;

pub(crate) use turns::{sweep as sweep_turns, sweep_until_stopped};

use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderValue, Method, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use ensemblr_base::{AccountId, MachineId};
use ensemblr_sync::wire::{
    ACCOUNT_KEY_PATH, ACCOUNT_PATH, ACCOUNTS_PATH, API_VERSION, App, BLOBS_PATH, CODES_PATH,
    EVENTS_PATH, ErrorBody, ErrorKind, FIND_ACCOUNT_PATH, MACHINES_PATH, MAX_EVENTS_BODY,
    MAX_PUBLISHED_BODY, MISSING_BLOBS_PATH, PUBLISHED_PATH, PULL_PATH, PUSH_PATH, Push,
    REMOVALS_PATH, RUNS_PATH, SERVER_PATH, SIGN_IN_PATH, ServerInfo, TASKS_PATH, TURNS_PATH,
    TYPING_PATH,
};
use uuid::Uuid;

use crate::blobs::BlobFiles;
use crate::clock::Clock;
use crate::config::Config;
use crate::hub::Hub;
use crate::mail::Mailer;
use crate::rate::RateLimits;
use crate::secret::CodeKey;
use crate::store::{Store, StoreError};
use crate::uploads::Uploads;

/// The largest request body the server reads, for the requests that don't
/// say otherwise.
const MAX_BODY: usize = 64 * 1024;

/// The largest body of a question about which blobs are missing, of a list
/// of scopes to remove, or of a pull: a few thousand hashes or ids, or one
/// short entry per Machine.
const MAX_MISSING_BODY: usize = 1024 * 1024;

/// What every handler shares.
#[derive(Debug, Clone)]
pub(crate) struct AppState(pub(crate) Arc<Shared>);

#[derive(Debug)]
pub(crate) struct Shared {
    pub(crate) config: Config,
    pub(crate) store: Arc<Store>,
    pub(crate) mailer: Arc<dyn Mailer>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) limits: RateLimits,
    pub(crate) hub: Arc<Hub>,
    pub(crate) blobs: BlobFiles,
    pub(crate) uploads: Uploads,
    /// The event batches each Account has being read and stored, held to
    /// the same few as its uploads: each holds up to a whole batch in
    /// memory.
    pub(crate) batches: Uploads,
    /// The large bodies (event batches, Published copies) being read across
    /// all Accounts, at most [`MAX_BODIES_ON_SERVER`](crate::uploads::MAX_BODIES_ON_SERVER).
    pub(crate) bodies: tokio::sync::Semaphore,
    /// The Published documents being sent to readers, at most
    /// [`MAX_DOCUMENTS_ON_SERVER`](crate::web::MAX_DOCUMENTS_ON_SERVER).
    pub(crate) documents: Arc<tokio::sync::Semaphore>,
    /// How many of those documents each reader's IP key is being sent.
    pub(crate) document_readers: crate::web::files::Readers,
    pub(crate) code_key: CodeKey,
}

impl AppState {
    pub(crate) fn new(shared: Shared) -> Self {
        Self(Arc::new(shared))
    }

    pub(crate) fn now(&self) -> i64 {
        self.0.clock.now()
    }

    /// Pushes `message` to the sockets of the Account's Machines of `app`
    /// other than `except`. A database that fails to say who they are is
    /// logged: the others pull or ask again at their next round, and the
    /// request that asked for the push has already done its work.
    async fn notify_others(
        &self,
        account: AccountId,
        (except, app): (MachineId, App),
        message: Push,
    ) {
        let others = self
            .store(move |store| store.other_machines(account, except, app))
            .await;
        if let Ok(machines) = others {
            self.0.hub.push(&machines, &message);
        } else {
            tracing::warn!(%account, "couldn't tell the Account's other Machines");
        }
    }

    /// Tells the Machines of `app` of the Accounts that share the Task of
    /// a turn `account` runs in it, if `account` is one of them, else only
    /// the Account's other Machines of `app`.
    async fn notify_turn(
        &self,
        account: AccountId,
        task: Uuid,
        (except, app): (MachineId, App),
        message: Push,
    ) {
        match self
            .store(move |store| store.turn_machines(task, account, except, app))
            .await
        {
            Ok(Some(machines)) => self.0.hub.push(&machines, &message),
            Ok(None) => self.notify_others(account, (except, app), message).await,
            Err(error) => tracing::warn!(%task, ?error, "couldn't notify the turn's Accounts"),
        }
    }

    /// Runs `work` on the database off the async threads.
    pub(crate) async fn store<T, F>(&self, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&Store) -> Result<T, StoreError> + Send + 'static,
    {
        let store = Arc::clone(&self.0.store);
        tokio::task::spawn_blocking(move || work(&store))
            .await
            .map_err(|error| ApiError::internal(&error))?
            .map_err(|error| ApiError::internal(&error))
    }
}

/// The API's routes.
pub(crate) fn router(state: AppState) -> Router {
    let small = Router::new()
        .route(SERVER_PATH, get(server_info))
        .route(CODES_PATH, post(sign_in::request_code))
        .route(SIGN_IN_PATH, post(sign_in::sign_in))
        .route(ACCOUNT_PATH, get(account::account))
        .route(ACCOUNT_KEY_PATH, put(account::replace_key))
        .route(FIND_ACCOUNT_PATH, post(sharing::find_account))
        .route(
            &format!("{ACCOUNTS_PATH}/{{id}}/key"),
            get(sharing::account_key),
        )
        .route(&format!("{TYPING_PATH}/{{task}}"), post(sharing::typing))
        .route(
            &format!("{MACHINES_PATH}/{{machine}}"),
            delete(account::sign_out_machine),
        )
        .route(PUSH_PATH, get(push::push))
        .route(TURNS_PATH, get(turns::turns))
        .route(
            &format!("{TURNS_PATH}/{{task}}"),
            post(turns::claim).put(turns::renew).delete(turns::release),
        )
        .route(RUNS_PATH, get(runs::run_requests).post(runs::request_run))
        .route(&format!("{RUNS_PATH}/{{id}}"), delete(runs::acknowledge))
        .route(
            &format!("{TASKS_PATH}/{{task}}"),
            delete(tasks::remove_task),
        )
        .layer(DefaultBodyLimit::max(MAX_BODY));
    // A Published copy's document is a few megabytes of JSON.
    let published = Router::new()
        .route(
            PUBLISHED_PATH,
            get(published::list).post(published::publish),
        )
        .route(
            &format!("{PUBLISHED_PATH}/{{id}}"),
            delete(published::unpublish),
        )
        .layer(DefaultBodyLimit::max(MAX_PUBLISHED_BODY));
    // A batch of events is far bigger than anything else a Machine posts.
    let events = Router::new()
        .route(EVENTS_PATH, post(events::store_events))
        .layer(DefaultBodyLimit::max(MAX_EVENTS_BODY));
    let missing = Router::new()
        .route(PULL_PATH, post(events::pull_events))
        .route(MISSING_BLOBS_PATH, post(blobs::missing_blobs))
        .route(REMOVALS_PATH, post(tasks::remove_scopes))
        .layer(DefaultBodyLimit::max(MAX_MISSING_BODY));
    // A blob streams to disk, and the handler holds it to the server's
    // limit on a file, so it needs no limit from the router.
    let blobs = Router::new()
        .route(
            &format!("{BLOBS_PATH}/{{hash}}"),
            get(blobs::get_blob).put(blobs::put_blob),
        )
        .layer(DefaultBodyLimit::disable());
    let web = crate::web::router(state.clone());
    small
        .merge(events)
        .merge(published)
        .merge(missing)
        .merge(blobs)
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(state)
        .merge(web)
}

/// `GET /v1/server`.
async fn server_info(State(state): State<AppState>) -> Json<ServerInfo> {
    Json(ServerInfo {
        api: API_VERSION,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        max_file: Some(state.0.config.limits.file.as_u64()),
        apps: App::ALL.to_vec(),
        takes_back: true,
    })
}

async fn not_found(uri: Uri) -> ApiError {
    ApiError::new(ErrorKind::NotFound, format!("nothing is at {}", uri.path()))
}

async fn method_not_allowed(method: Method, uri: Uri) -> ApiError {
    ApiError::new(
        ErrorKind::NotFound,
        format!("nothing answers {method} at {}", uri.path()),
    )
}

/// The Task id `text` spells, or the refusal of one that doesn't.
fn task_id(text: &str) -> Result<Uuid, ApiError> {
    text.parse()
        .map_err(|_| ApiError::invalid("that isn't a Task id"))
}

/// A refusal, answered as an [`ErrorBody`] with its kind's status.
#[derive(Debug)]
pub(crate) struct ApiError(ErrorBody);

impl ApiError {
    /// What the refusal says.
    pub(crate) const fn body(&self) -> &ErrorBody {
        &self.0
    }

    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self(ErrorBody {
            kind,
            message: message.into(),
            retry_after_seconds: None,
        })
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::InvalidRequest, message)
    }

    pub(crate) fn rate_limited(seconds: u32) -> Self {
        Self(ErrorBody {
            kind: ErrorKind::RateLimited,
            message: format!("too many tries; wait {seconds} seconds and try again"),
            retry_after_seconds: Some(seconds),
        })
    }

    /// Logs `error`, which the client never sees, and answers that the
    /// server failed.
    pub(crate) fn internal(error: &dyn std::error::Error) -> Self {
        tracing::error!(%error, "a request failed");
        Self::new(ErrorKind::Internal, "something went wrong on the server")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = axum::http::StatusCode::from_u16(self.0.kind.status())
            .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
        let retry_after = self.0.retry_after_seconds;
        let mut response = (status, Json(self.0)).into_response();
        if let Some(seconds) = retry_after {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
        }
        response
    }
}
