//! The server's web pages (ADR 0095, 0098): each Published copy at
//! `/p/{id}`, the ciphertext its page decrypts, and the sign-in in front of
//! them when only this server's Accounts may open them.
//!
//! The copy's page is the same for every copy: a fixed shell whose one
//! script fetches `/p/{id}/document` and `/p/{id}/files/{n}` and decrypts
//! them with the key after the address's `#`, which the browser never
//! sends. The server reads none of it.
//!
//! Every answer carries the same headers: no sniffing, no referrer, no
//! caching and no indexing. A page also carries its Content-Security-Policy.

pub(crate) mod files;
mod login;
pub(crate) mod page;
mod reader;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use ensemblr_sync::wire::PUBLISHED_PAGE_PREFIX;

use crate::api::extract::ClientIp;
use crate::api::{ApiError, AppState};
use crate::config::PublishedAudience;
use crate::rate::{Rule, ip_key};
use crate::secret::token_hash;

/// The cookie a signed-in visitor carries.
const SESSION_COOKIE: &str = "concierge_session";

/// The most a form on these pages posts.
const MAX_FORM: usize = 16 * 1024;

/// The Published documents the whole server sends at once. Each is held in
/// memory, up to `MAX_PUBLISHED_DOCUMENT`, until its reader has it all.
pub(crate) const MAX_DOCUMENTS_ON_SERVER: usize = 16;

/// The pages' routes. The reader's shell is built here, once.
pub(crate) fn router(state: AppState) -> Router {
    reader::prepare();
    let base = format!("{PUBLISHED_PAGE_PREFIX}{{id}}");
    Router::new()
        .route(&base, get(show).post(login::form))
        .route(&format!("{base}/document"), get(files::document))
        .route(&format!("{base}/files/{{n}}"), get(files::file))
        .layer(DefaultBodyLimit::max(MAX_FORM))
        .with_state(state)
}

/// A request that went wrong on the server, answered as a page.
pub(super) struct WebError;

impl From<ApiError> for WebError {
    /// The page's error for any [`ApiError`].
    ///
    /// The error is dropped: `ApiError` has logged what went wrong, and the
    /// visitor needs none of it.
    fn from(_: ApiError) -> Self {
        Self
    }
}

impl IntoResponse for WebError {
    /// Answers with a `500` page that asks to try again.
    fn into_response(self) -> Response {
        html(
            StatusCode::INTERNAL_SERVER_ERROR,
            &page::message_page(
                "Something went wrong",
                "The server couldn't show this page. Try again in a moment.",
            ),
        )
    }
}

/// Counts one request against `ip`'s window of reader requests in `state`,
/// and answers `429` with how long to wait when it is full, `None` otherwise.
/// Pages and ciphertext are served without a sign-in on some servers, and
/// each request reaches the database, so a client can't ask without end.
pub(super) fn throttle(state: &AppState, ip: std::net::IpAddr) -> Option<Response> {
    let key = ip_key(ip);
    let wait = state
        .0
        .limits
        .admit(&[(Rule::ReadersPerIp, key.as_str())], state.now())
        .err()?;
    let mut response = html(
        StatusCode::TOO_MANY_REQUESTS,
        &page::message_page("Too many requests", "Wait a moment and try again."),
    );
    response
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from(wait));
    Some(response)
}

/// Adds the headers every answer of these pages carries.
pub(super) fn secure(headers: &mut HeaderMap) {
    for (name, value) in [
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::CACHE_CONTROL, "no-store"),
        (HeaderName::from_static("x-robots-tag"), "noindex, nofollow"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
}

/// A page of `body` with the status `status`, with the policy that keeps
/// script and frames out of it.
pub(super) fn html(status: StatusCode, body: &str) -> Response {
    let policy = HeaderValue::from_static(page::CONTENT_SECURITY_POLICY);
    page_under(status, body.to_owned(), policy)
}

/// A page of `body` with the status `status`, under the content security
/// policy `policy` and the headers every answer carries.
pub(super) fn page_under(status: StatusCode, body: String, policy: HeaderValue) -> Response {
    let mut response = (status, body).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY, policy);
    secure(headers);
    response
}

/// The page for an address with nothing behind it.
pub(super) fn not_found() -> Response {
    html(
        StatusCode::NOT_FOUND,
        &page::message_page(
            "Nothing here",
            "There's no Published copy at this address. It may have been unpublished.",
        ),
    )
}

/// What a visitor to a copy may see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Access {
    /// The copy is theirs to read.
    Open,
    /// The server wants them signed in first.
    SignIn,
    /// There is no copy, or the server shows none.
    Missing,
}

/// Decides what the visitor with `headers` may see of the copy `id`.
pub(super) async fn access(
    state: &AppState,
    headers: &HeaderMap,
    id: &str,
) -> Result<Access, ApiError> {
    let audience = state.0.config.published.open_to;
    if audience == PublishedAudience::Nobody {
        return Ok(Access::Missing);
    }
    let lookup = id.to_owned();
    if !state.store(move |store| store.copy_exists(&lookup)).await? {
        return Ok(Access::Missing);
    }
    if audience == PublishedAudience::Anyone {
        return Ok(Access::Open);
    }
    let Some(token) = session_token(headers) else {
        return Ok(Access::SignIn);
    };
    let (hash, now) = (token_hash(token), state.now());
    let signed_in = state
        .store(move |store| store.web_session_active(&hash, now))
        .await?;
    Ok(if signed_in {
        Access::Open
    } else {
        Access::SignIn
    })
}

/// The session token the request's cookies carry, if any.
fn session_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|cookie| {
            cookie
                .trim()
                .strip_prefix(SESSION_COOKIE)?
                .strip_prefix('=')
        })
        .filter(|token| !token.is_empty())
}

/// `GET /p/{id}`: the reader's shell, or the sign-in in front of it.
async fn show(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, WebError> {
    if let Some(refused) = throttle(&state, ip) {
        return Ok(refused);
    }
    Ok(match access(&state, &headers, &id).await? {
        Access::Missing => not_found(),
        Access::SignIn => html(StatusCode::OK, &page::sign_in_page(None)),
        Access::Open => reader::shell(),
    })
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue, header};

    use super::session_token;

    #[test]
    fn the_session_token_is_found_among_other_cookies() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("theme=dark; concierge_session=abc123; other=1"),
        );
        assert_eq!(session_token(&headers), Some("abc123"));
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("concierge_session_x=nope; concierge_session="),
        );
        assert_eq!(session_token(&headers), None);
    }
}
