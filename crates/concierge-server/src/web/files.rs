//! `GET /p/{id}/document` and `GET /p/{id}/files/{n}`: a Published copy's
//! encrypted page and files, which the reader decrypts in the browser
//! (ADR 0098). The server sends them as bytes it can't read.

use std::io::ErrorKind;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tokio::fs::File;

use super::{Access, WebError, access, secure, throttle};
use crate::api::extract::ClientIp;
use crate::api::{ApiError, AppState};

/// No browser renders these bytes, and only this server's pages fetch them.
const BYTES_POLICY: &str = "default-src 'none'; sandbox";

/// `GET /p/{id}/document`: the encrypted page.
pub(super) async fn document(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, WebError> {
    if let Some(refused) = throttle(&state, ip) {
        return Ok(refused);
    }
    if let Some(refused) = refusal(access(&state, &headers, &id).await?) {
        return Ok(refused);
    }
    let found = state.store(move |store| store.copy_document(&id)).await?;
    Ok(match found {
        Some(document) => {
            let length = u64::try_from(document.len()).unwrap_or(u64::MAX);
            ciphertext(Body::from(document), length)
        }
        None => status(StatusCode::NOT_FOUND),
    })
}

/// `GET /p/{id}/files/{n}`: one of the copy's files, encrypted.
pub(super) async fn file(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Path((id, number)): Path<(String, String)>,
) -> Result<Response, WebError> {
    if let Some(refused) = throttle(&state, ip) {
        return Ok(refused);
    }
    if let Some(refused) = refusal(access(&state, &headers, &id).await?) {
        return Ok(refused);
    }
    let Ok(number) = number.parse::<u32>() else {
        return Ok(status(StatusCode::NOT_FOUND));
    };
    let Some((account, hash)) = state
        .store(move |store| store.copy_file(&id, number))
        .await?
    else {
        return Ok(status(StatusCode::NOT_FOUND));
    };
    let opened = match File::open(state.0.blobs.path(account, &hash)).await {
        Ok(opened) => opened,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(status(StatusCode::NOT_FOUND));
        }
        Err(error) => return Err(ApiError::internal(&error).into()),
    };
    let length = opened
        .metadata()
        .await
        .map_err(|error| ApiError::internal(&error))?
        .len();
    Ok(ciphertext(crate::blobs::body_of(opened), length))
}

/// The answer to a reader the server doesn't let in: not found, or a
/// sign-in it has to do on the copy's page first.
fn refusal(access: Access) -> Option<Response> {
    match access {
        Access::Open => None,
        Access::SignIn => Some(status(StatusCode::FORBIDDEN)),
        Access::Missing => Some(status(StatusCode::NOT_FOUND)),
    }
}

/// An empty answer with `code` and the usual headers.
fn status(code: StatusCode) -> Response {
    let mut response = code.into_response();
    secure(response.headers_mut());
    response
}

/// Encrypted bytes, which nothing but this server's own page may take.
fn ciphertext(body: Body, length: u64) -> Response {
    let mut response = Response::new(body);
    let headers = response.headers_mut();
    secure(headers);
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(BYTES_POLICY),
    );
    response
}
