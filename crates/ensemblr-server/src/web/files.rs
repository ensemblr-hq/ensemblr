//! `GET /p/{id}/document` and `GET /p/{id}/files/{n}`: a Published copy's
//! encrypted page and files, which the reader decrypts in the browser
//! (ADR 0098). The server sends them as bytes it can't read.

use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use tokio::fs::File;

use super::{Access, WebError, access, secure, throttle};
use crate::api::extract::ClientIp;
use crate::api::{ApiError, AppState};
use crate::rate::ip_key;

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
    let Some(reader) = ReaderPlace::take(&state.0.document_readers, ip_key(ip)) else {
        return Ok(busy());
    };
    let documents = state.0.documents.clone();
    let Ok(Ok(permit)) = tokio::time::timeout(DOCUMENT_WAIT, documents.acquire_owned()).await
    else {
        return Ok(busy());
    };
    let found = state.store(move |store| store.copy_document(&id)).await?;
    Ok(match found {
        Some(document) => {
            let length = u64::try_from(document.len()).unwrap_or(u64::MAX);
            let body = held_until_sent(document, (permit, reader), DOCUMENT_DEADLINE);
            ciphertext(body, length)
        }
        None => status(StatusCode::NOT_FOUND),
    })
}

/// The answer to a reader with no place among the documents being sent.
fn busy() -> Response {
    let mut busy = status(StatusCode::SERVICE_UNAVAILABLE);
    busy.headers_mut().insert(
        header::RETRY_AFTER,
        HeaderValue::from(DOCUMENT_WAIT.as_secs()),
    );
    busy
}

/// How long a reader waits for a place among the documents being sent.
const DOCUMENT_WAIT: Duration = Duration::from_secs(10);

/// What a document is sent in, copied out a piece at a time.
const DOCUMENT_CHUNK: usize = 64 * 1024;

/// How long a document may take to reach its reader. Past it the server
/// drops the document and its places, even for a reader that stopped
/// reading, and the answer ends unfinished.
const DOCUMENT_DEADLINE: Duration = Duration::from_secs(120);

/// The documents one reader's IP key is sent at once, so one reader can't
/// take every place on the server.
const DOCUMENTS_PER_READER: usize = 2;

/// How many documents each reader's IP key is being sent.
pub(crate) type Readers = Arc<Mutex<HashMap<String, usize>>>;

/// One of an IP key's [`DOCUMENTS_PER_READER`] places, given back as it
/// drops.
struct ReaderPlace {
    readers: Readers,
    key: String,
}

impl ReaderPlace {
    /// A place for `key`, unless it holds all of its own already.
    fn take(readers: &Readers, key: String) -> Option<Self> {
        let mut held = lock(readers);
        let count = held.entry(key.clone()).or_default();
        if *count >= DOCUMENTS_PER_READER {
            return None;
        }
        *count += 1;
        drop(held);
        Some(Self {
            readers: Arc::clone(readers),
            key,
        })
    }
}

impl Drop for ReaderPlace {
    fn drop(&mut self) {
        let mut held = lock(&self.readers);
        if let Some(count) = held.get_mut(&self.key) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                held.remove(&self.key);
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `document` as a body that keeps it, and `places`, until the last piece
/// is taken, the reader goes or `deadline` passes, so a slow reader's copy
/// counts as held but a stalled one can't hold it for ever.
fn held_until_sent<P: Send + 'static>(document: Vec<u8>, places: P, deadline: Duration) -> Body {
    let held = Arc::new(Mutex::new(Some((document, places))));
    // The body isn't polled while its reader stalls, so a task of its own
    // ends the hold.
    let expiring = Arc::downgrade(&held);
    tokio::spawn(async move {
        tokio::time::sleep(deadline).await;
        if let Some(held) = expiring.upgrade() {
            lock(&held).take();
        }
    });
    Body::from_stream(stream::unfold(Some((held, 0)), |state| async move {
        let (held, sent) = state?;
        let piece = match lock(&held).as_ref() {
            Some((document, _)) => document
                .get(sent..document.len().min(sent + DOCUMENT_CHUNK))
                .map(Bytes::copy_from_slice),
            None => return Some((Err(io::Error::from(ErrorKind::TimedOut)), None)),
        };
        let piece = piece.filter(|piece| !piece.is_empty())?;
        let sent = sent + piece.len();
        Some((Ok(piece), Some((held, sent))))
    }))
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

    use std::time::Duration;

    use axum::body::to_bytes;
    use futures_util::StreamExt as _;
    use tokio::sync::Semaphore;

    use super::{
        DOCUMENT_CHUNK, DOCUMENT_DEADLINE, DOCUMENTS_PER_READER, ReaderPlace, Readers,
        held_until_sent, lock,
    };

    #[tokio::test]
    async fn a_document_keeps_its_place_until_the_reader_has_all_of_it() {
        let places = Arc::new(Semaphore::new(1));
        let document: Vec<u8> = (0..=255).cycle().take(3 * DOCUMENT_CHUNK + 7).collect();
        let permit = places.clone().try_acquire_owned().unwrap();

        let body = held_until_sent(document.clone(), permit, DOCUMENT_DEADLINE);
        assert_eq!(places.available_permits(), 0);
        let sent = to_bytes(body, usize::MAX).await.unwrap();

        assert_eq!(sent, document);
        assert_eq!(places.available_permits(), 1);
    }

    #[tokio::test]
    async fn a_reader_that_stops_reading_loses_its_place_at_the_deadline() {
        let places = Arc::new(Semaphore::new(1));
        let document = vec![7; 3 * DOCUMENT_CHUNK];
        let permit = places.clone().try_acquire_owned().unwrap();

        let mut body =
            held_until_sent(document, permit, Duration::from_millis(50)).into_data_stream();
        assert!(body.next().await.unwrap().is_ok());
        tokio::time::sleep(Duration::from_millis(200)).await;

        assert_eq!(places.available_permits(), 1);
        assert!(body.next().await.unwrap().is_err());
        assert!(body.next().await.is_none());
    }

    #[test]
    fn one_reader_holds_only_its_own_few_places_and_gives_them_back() {
        let readers = Readers::default();
        let held: Vec<_> = (0..DOCUMENTS_PER_READER)
            .map(|_| ReaderPlace::take(&readers, "192.0.2.1".to_owned()).unwrap())
            .collect();

        assert!(ReaderPlace::take(&readers, "192.0.2.1".to_owned()).is_none());
        let other = ReaderPlace::take(&readers, "192.0.2.2".to_owned()).unwrap();
        drop(held);
        drop(other);

        assert!(lock(&readers).is_empty());
        assert!(ReaderPlace::take(&readers, "192.0.2.1".to_owned()).is_some());
    }
}
