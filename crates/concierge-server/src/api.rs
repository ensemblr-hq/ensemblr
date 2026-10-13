//! The HTTP API under `/v1/`, as `concierge_sync::wire` describes it.

mod account;
mod extract;
mod push;
mod sign_in;

use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderValue, Method, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use concierge_sync::wire::{
    ACCOUNT_PATH, API_VERSION, CODES_PATH, ErrorBody, ErrorKind, MACHINES_PATH, PUSH_PATH,
    SERVER_PATH, SIGN_IN_PATH, ServerInfo,
};

use crate::clock::Clock;
use crate::config::Config;
use crate::hub::Hub;
use crate::mail::Mailer;
use crate::rate::RateLimits;
use crate::secret::CodeKey;
use crate::store::{Store, StoreError};

/// The largest request body the server reads.
const MAX_BODY: usize = 64 * 1024;

/// What every handler shares.
#[derive(Debug, Clone)]
pub(crate) struct AppState(Arc<Shared>);

#[derive(Debug)]
pub(crate) struct Shared {
    pub(crate) config: Config,
    pub(crate) store: Arc<Store>,
    pub(crate) mailer: Arc<dyn Mailer>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) limits: RateLimits,
    pub(crate) hub: Arc<Hub>,
    pub(crate) code_key: CodeKey,
}

impl AppState {
    pub(crate) fn new(shared: Shared) -> Self {
        Self(Arc::new(shared))
    }

    fn now(&self) -> i64 {
        self.0.clock.now()
    }

    /// Runs `work` on the database off the async threads.
    async fn store<T, F>(&self, work: F) -> Result<T, ApiError>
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
    Router::new()
        .route(SERVER_PATH, get(server_info))
        .route(CODES_PATH, post(sign_in::request_code))
        .route(SIGN_IN_PATH, post(sign_in::sign_in))
        .route(ACCOUNT_PATH, get(account::account))
        .route(
            &format!("{MACHINES_PATH}/{{machine}}"),
            delete(account::sign_out_machine),
        )
        .route(PUSH_PATH, get(push::push))
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(state)
}

/// `GET /v1/server`.
async fn server_info() -> Json<ServerInfo> {
    Json(ServerInfo {
        api: API_VERSION,
        version: env!("CARGO_PKG_VERSION").to_owned(),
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

/// A refusal, answered as an [`ErrorBody`] with its kind's status.
#[derive(Debug)]
pub(crate) struct ApiError(ErrorBody);

impl ApiError {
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
