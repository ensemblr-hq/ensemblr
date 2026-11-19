//! `GET /p/{id}/document` and `GET /p/{id}/files/{n}`: a Published copy's
//! encrypted page and files, which the reader decrypts in the browser
//! (ADR 0098). The server sends them as bytes it can't read.

use std::convert::Infallible;
use std::io::ErrorKind;
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use tokio::fs::File;
use tokio::sync::OwnedSemaphorePermit;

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
    let documents = state.0.documents.clone();
    let Ok(Ok(permit)) = tokio::time::timeout(DOCUMENT_WAIT, documents.acquire_owned()).await
    else {
        let mut busy = status(StatusCode::SERVICE_UNAVAILABLE);
        busy.headers_mut().insert(
            header::RETRY_AFTER,
            HeaderValue::from(DOCUMENT_WAIT.as_secs()),
        );
        return Ok(busy);
    };
    let found = state.store(move |store| store.copy_document(&id)).await?;
    Ok(match found {
        Some(document) => {
            let length = u64::try_from(document.len()).unwrap_or(u64::MAX);
            ciphertext(held_until_sent(document, permit), length)
        }
        None => status(StatusCode::NOT_FOUND),
    })
}

/// How long a reader waits for a place among the documents being sent.
const DOCUMENT_WAIT: Duration = Duration::from_secs(10);

/// What a document is sent in, copied out a piece at a time.
const DOCUMENT_CHUNK: usize = 64 * 1024;

/// `document` as a body that keeps it, and `permit`, until the last piece
/// is taken or the reader goes, so a slow reader's copy counts as held.
fn held_until_sent(document: Vec<u8>, permit: OwnedSemaphorePermit) -> Body {
    Body::from_stream(stream::unfold(
        (document, 0, permit),
        |(document, sent, permit)| async move {
            let end = document.len().min(sent + DOCUMENT_CHUNK);
            let piece = Bytes::copy_from_slice(document.get(sent..end)?);
            (sent < end).then_some((Ok::<_, Infallible>(piece), (document, end, permit)))
        },
    ))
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::body::to_bytes;
    use tokio::sync::Semaphore;

    use super::{DOCUMENT_CHUNK, held_until_sent};

    #[tokio::test]
    async fn a_document_keeps_its_place_until_the_reader_has_all_of_it() {
        let places = Arc::new(Semaphore::new(1));
        let document: Vec<u8> = (0..=255).cycle().take(3 * DOCUMENT_CHUNK + 7).collect();
        let permit = places.clone().try_acquire_owned().unwrap();

        let body = held_until_sent(document.clone(), permit);
        assert_eq!(places.available_permits(), 0);
        let sent = to_bytes(body, usize::MAX).await.unwrap();

        assert_eq!(sent, document);
        assert_eq!(places.available_permits(), 1);
    }
}
