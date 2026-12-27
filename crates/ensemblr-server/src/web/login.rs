//! The sign-in in front of a Published copy that only this server's
//! Accounts may open (ADR 0095): the emailed code, traded for a session.
//! Both forms post to the copy's own address, `POST /p/{id}`, so the key
//! after its `#` stays in the browser (ADR 0098).

use std::net::IpAddr;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{FromRequest as _, Path, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use ensemblr_base::{EmailAddress, SignInCode};
use ensemblr_sync::wire::{ErrorKind, published_page_path};

use super::page::{code_page, sign_in_page};
use super::{WebError, html, not_found, secure};
use crate::api::extract::ClientIp;
use crate::api::sign_in::{admit_sign_in, count_wrong_code, send_code};
use crate::api::{ApiError, AppState};
use crate::clock::millis;
use crate::config::PublishedAudience;
use crate::rate::ip_key;
use crate::secret::{code_hash, new_token, token_hash};
use crate::store::WebSignIn;

/// How long a visitor stays signed in.
const SESSION_LIFETIME: Duration = Duration::from_hours(720);

const ONLY_ACCOUNTS: &str = "Only people with an Account on this server can read this copy.";

/// How long a posted form may take to arrive: it is a few hundred bytes,
/// so one still coming after this holds no connection, nor a shutdown.
const FORM_DEADLINE: Duration = Duration::from_secs(30);

/// The body of `request`, a form up to the route's limit, or the status to
/// answer when it is larger or hasn't arrived within `deadline`.
async fn read_form(request: Request, deadline: Duration) -> Result<Bytes, StatusCode> {
    match tokio::time::timeout(deadline, Bytes::from_request(request, &())).await {
        Ok(Ok(form)) => Ok(form),
        Ok(Err(rejection)) => Err(rejection.status()),
        Err(_) => Err(StatusCode::REQUEST_TIMEOUT),
    }
}

/// What a posted form holds.
fn field(form: &Bytes, name: &str) -> String {
    form_urlencoded::parse(form)
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.trim().to_owned())
        .unwrap_or_default()
}

/// Whether the copy `id` is one this server asks for a sign-in to read.
async fn needs_sign_in(state: &AppState, id: &str) -> Result<bool, ApiError> {
    if state.0.config.published.open_to != PublishedAudience::Accounts {
        return Ok(false);
    }
    let lookup = id.to_owned();
    state.store(move |store| store.copy_exists(&lookup)).await
}

/// `POST /p/{id}`: the code form when it holds a code, else the address
/// form. Takes the server's `state`, the visitor's address `ip`, the copy's
/// `id` and the `request` with the form, and answers with the next page, or
/// the sign-in page when the address isn't one.
///
/// # Errors
///
/// [`WebError`] when the store or the randomness fails.
pub(super) async fn form(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(id): Path<String>,
    request: Request,
) -> Result<Response, WebError> {
    if let Some(refused) = super::throttle(&state, ip) {
        return Ok(refused);
    }
    if !needs_sign_in(&state, &id).await? {
        return Ok(not_found());
    }
    let form = match read_form(request, FORM_DEADLINE).await {
        Ok(form) => form,
        Err(code) => {
            let mut refused = code.into_response();
            secure(refused.headers_mut());
            return Ok(refused);
        }
    };
    let Ok(email) = EmailAddress::parse(&field(&form, "email")) else {
        let notice = "That doesn't look like an email address.";
        return Ok(html(StatusCode::OK, &sign_in_page(Some(notice))));
    };
    if form_urlencoded::parse(&form).any(|(key, _)| key == "code") {
        sign_in(&state, ip, &id, email, &form).await
    } else {
        request_code(&state, ip, &email).await
    }
}

/// Mails a code to `email`, if it has an Account, under `state`'s limits for
/// the address `ip`. Answers with the code form, or the address form and why
/// no code went out.
///
/// # Errors
///
/// None today: a failure to send is told on the page.
async fn request_code(
    state: &AppState,
    ip: IpAddr,
    email: &EmailAddress,
) -> Result<Response, WebError> {
    match send_code(state, ip, email, true).await {
        Ok(_) => Ok(html(StatusCode::OK, &code_page(email.as_str(), None))),
        Err(error) => {
            let notice = notice_for(&error);
            Ok(html(StatusCode::OK, &sign_in_page(Some(&notice))))
        }
    }
}

/// What to tell a visitor whose code couldn't be sent.
fn notice_for(error: &ApiError) -> String {
    let body = error.body();
    match body.kind {
        ErrorKind::RateLimited => {
            let wait = body.retry_after_seconds.unwrap_or(60);
            format!("Too many tries. Wait {wait} seconds and try again.")
        }
        ErrorKind::SignUpsClosed | ErrorKind::DomainNotAllowed => ONLY_ACCOUNTS.to_owned(),
        ErrorKind::MailFailed => "The server couldn't send the code. Try again later.".to_owned(),
        _ => "Something went wrong on the server. Try again in a moment.".to_owned(),
    }
}

/// Trades the code in `form` for `email`'s session, as a Machine's sign-in
/// checks it, and sends the visitor at `ip` on to the copy `id`. Answers
/// with that redirect, or a page that says why not.
///
/// # Errors
///
/// [`WebError`] when the store of `state` or the randomness fails.
async fn sign_in(
    state: &AppState,
    ip: IpAddr,
    id: &str,
    email: EmailAddress,
    form: &Bytes,
) -> Result<Response, WebError> {
    let now = state.now();
    let ip = ip_key(ip);
    let limits = &state.0.limits;
    let admitted = admit_sign_in(limits, &ip, email.as_str(), now);
    if let Err(wait) = admitted {
        let notice = format!("Too many tries. Wait {wait} seconds and try again.");
        return Ok(html(
            StatusCode::OK,
            &code_page(email.as_str(), Some(&notice)),
        ));
    }
    let Ok(code) = SignInCode::parse(&field(form, "code")) else {
        let notice = "That isn't the code we sent.";
        return Ok(html(
            StatusCode::OK,
            &code_page(email.as_str(), Some(notice)),
        ));
    };
    let hash = code_hash(&state.0.code_key, &email, &code);
    let token = new_token().map_err(|error| ApiError::internal(&error))?;
    let session = token_hash(token.as_str());
    let expires = now + millis(SESSION_LIFETIME);
    let lookup = email.clone();
    let outcome = state
        .store(move |store| store.web_sign_in((&lookup, &hash), (&session, now, expires)))
        .await?;
    Ok(match outcome {
        WebSignIn::SignedIn => signed_in(state, id, token.as_str()),
        WebSignIn::WrongCode => {
            count_wrong_code(limits, &ip, email.as_str(), now);
            let notice = "That isn't the code we sent.";
            html(StatusCode::OK, &code_page(email.as_str(), Some(notice)))
        }
        WebSignIn::NoCode => {
            let notice = "That code has expired or was used up. Ask for a new one.";
            html(StatusCode::OK, &sign_in_page(Some(notice)))
        }
        WebSignIn::NoAccount => html(StatusCode::OK, &sign_in_page(Some(ONLY_ACCOUNTS))),
    })
}

/// Sends the visitor to the copy with their session in a cookie.
fn signed_in(state: &AppState, id: &str, token: &str) -> Response {
    let secure_cookie = state
        .0
        .config
        .address
        .as_deref()
        .is_some_and(|address| address.starts_with("https://"));
    let cookie = format!(
        "concierge_session={token}; Path=/p; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_LIFETIME.as_secs(),
        if secure_cookie { "; Secure" } else { "" }
    );
    let mut response = StatusCode::SEE_OTHER.into_response();
    let headers = response.headers_mut();
    secure(headers);
    if let Ok(value) = HeaderValue::try_from(cookie) {
        headers.insert(header::SET_COOKIE, value);
    }
    if let Ok(value) = HeaderValue::try_from(published_page_path(id)) {
        headers.insert(header::LOCATION, value);
    }
    response
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::body::{Body, Bytes};
    use axum::http::StatusCode;
    use futures_util::{StreamExt as _, stream};

    use super::read_form;

    #[tokio::test]
    async fn a_form_that_never_finishes_arriving_is_refused_at_the_deadline() {
        let started =
            stream::once(async { Ok::<_, std::io::Error>(Bytes::from_static(b"email=a")) })
                .chain(stream::pending());
        let request = axum::http::Request::builder()
            .body(Body::from_stream(started))
            .unwrap();
        let read = tokio::time::timeout(
            Duration::from_secs(10),
            read_form(request, Duration::from_millis(100)),
        )
        .await
        .expect("the deadline should end the read");
        assert_eq!(read.unwrap_err(), StatusCode::REQUEST_TIMEOUT);
    }
}
