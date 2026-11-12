//! The sign-in in front of a Published copy that only this server's
//! Accounts may open (ADR 0095): the emailed code, traded for a session.
//! Both forms post to the copy's own address, `POST /p/{id}`, so the key
//! after its `#` stays in the browser (ADR 0098).

use std::net::IpAddr;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use ensemblr_base::{EmailAddress, SignInCode};
use ensemblr_sync::wire::{ErrorKind, published_page_path};

use super::page::{code_page, sign_in_page};
use super::{WebError, html, not_found, secure};
use crate::api::extract::ClientIp;
use crate::api::sign_in::{admit_sign_in, send_code};
use crate::api::{ApiError, AppState};
use crate::clock::millis;
use crate::config::PublishedAudience;
use crate::rate::{Rule, ip_key};
use crate::secret::{code_hash, new_session_token, token_hash};
use crate::store::WebSignIn;

/// How long a visitor stays signed in.
const SESSION_LIFETIME: Duration = Duration::from_hours(720);

const ONLY_ACCOUNTS: &str = "Only people with an Account on this server can read this copy.";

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
/// form.
pub(super) async fn form(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(id): Path<String>,
    form: Bytes,
) -> Result<Response, WebError> {
    if let Some(refused) = super::throttle(&state, ip) {
        return Ok(refused);
    }
    if !needs_sign_in(&state, &id).await? {
        return Ok(not_found());
    }
    if form_urlencoded::parse(&form).any(|(key, _)| key == "code") {
        sign_in(&state, ip, &id, &form).await
    } else {
        request_code(&state, ip, &form).await
    }
}

/// Mails a code, if the address has an Account.
async fn request_code(state: &AppState, ip: IpAddr, form: &Bytes) -> Result<Response, WebError> {
    let typed = field(form, "email");
    let Ok(email) = EmailAddress::parse(&typed) else {
        let notice = "That doesn't look like an email address.";
        return Ok(html(StatusCode::OK, &sign_in_page(Some(notice))));
    };
    match send_code(state, ip, &email, true).await {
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

/// Trades the code for a session, as a Machine's sign-in checks it, and
/// sends the visitor on to the copy.
async fn sign_in(
    state: &AppState,
    ip: IpAddr,
    id: &str,
    form: &Bytes,
) -> Result<Response, WebError> {
    let typed = field(form, "email");
    let Ok(email) = EmailAddress::parse(&typed) else {
        let notice = "That doesn't look like an email address.";
        return Ok(html(StatusCode::OK, &sign_in_page(Some(notice))));
    };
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
    let token = new_session_token().map_err(|error| ApiError::internal(&error))?;
    let session = token_hash(&token);
    let expires = now + millis(SESSION_LIFETIME);
    let lookup = email.clone();
    let outcome = state
        .store(move |store| store.web_sign_in((&lookup, &hash), (&session, now, expires)))
        .await?;
    Ok(match outcome {
        WebSignIn::SignedIn => signed_in(state, id, &token),
        WebSignIn::WrongCode => {
            limits.count(Rule::WrongCodesPerAddress, email.as_str(), now);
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
