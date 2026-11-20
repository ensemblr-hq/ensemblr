//! `PUT`, `GET /v1/blobs/{hash}` and `POST /v1/blobs/missing`: files by
//! their hash (ADR 0074).

use std::collections::HashSet;
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use ensemblr_base::AccountId;
use ensemblr_event::{BlobHash, BlobHasher};
use ensemblr_sync::wire::{BlobList, ErrorKind};
use futures_util::StreamExt as _;
use serde::Deserialize;
use tokio::fs::File;
use tokio::io::AsyncWriteExt as _;
use tokio::time::{Instant, timeout_at};
use uuid::Uuid;

use super::extract::{Authenticated, JsonBody};
use super::{ApiError, AppState};
use crate::blobs::Partial;
use crate::secret::random_id_bytes;
use crate::store::Recorded;
use crate::uploads::BLOB_DEADLINE;

/// The most hashes one question about what is missing may hold.
pub(super) const MAX_MISSING: usize = 10_000;

fn invalid_hash() -> ApiError {
    ApiError::invalid("that isn't a blob hash: it is 64 lowercase hex characters")
}

fn not_held() -> ApiError {
    ApiError::new(
        ErrorKind::NotFound,
        "this Account holds no blob with that hash",
    )
}

fn too_large(size: u64, limit: u64) -> ApiError {
    ApiError::new(
        ErrorKind::TooLarge,
        format!("the file is {size} bytes, and this server keeps files up to {limit} bytes"),
    )
}

fn account_full(limit: u64) -> ApiError {
    ApiError::new(
        ErrorKind::AccountFull,
        format!("storing the file would take this Account over its limit of {limit} bytes"),
    )
}

/// What went wrong writing a blob to disk, which the client never sees.
fn disk(error: &std::io::Error) -> ApiError {
    ApiError::internal(error)
}

/// `PUT /v1/blobs/{hash}`: keeps the bytes of the body if they hash to
/// `hash`.
pub(super) async fn put_blob(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(hash): Path<String>,
    headers: HeaderMap,
    body: Body,
) -> Result<StatusCode, ApiError> {
    let hash: BlobHash = hash.parse().map_err(|_| invalid_hash())?;
    let account = signed_in.owner.account.id;
    let limits = state.0.config.limits;
    let (file_limit, account_limit) = (limits.file.as_u64(), limits.account.as_u64());
    let announced = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok());
    if let Some(size) = announced.filter(|size| *size > file_limit) {
        return Err(too_large(size, file_limit));
    }
    let path = state.0.blobs.path(account, &hash);
    if held_on_disk(&state, account, hash).await? {
        return Ok(StatusCode::NO_CONTENT);
    }
    // A row without its file is a repair, which `record_blob` takes as held.
    let repairing = state
        .store(move |store| store.blob_size(account, &hash))
        .await?
        .is_some();
    // What the Account has room for: a body that doesn't announce its
    // length is read only that far, as one that does is checked against it.
    let room = if repairing {
        file_limit
    } else {
        let used = state.store(move |store| store.blob_usage(account)).await?;
        if announced.is_some_and(|size| used.saturating_add(size) > account_limit) {
            return Err(account_full(account_limit));
        }
        account_limit.saturating_sub(used)
    };
    let deadline = Instant::now() + BLOB_DEADLINE;
    // Few uploads at once, so a flood can't fill the disk between checks.
    let _upload = timeout_at(deadline, state.0.uploads.start(account))
        .await
        .map_err(|_| cut_off())?
        .map_err(|error| ApiError::internal(&error))?;
    let Some(directory) = path.parent() else {
        return Err(ApiError::new(
            ErrorKind::Internal,
            "the blob has no directory",
        ));
    };
    tokio::fs::create_dir_all(directory)
        .await
        .map_err(|error| disk(&error))?;
    let mut partial = Partial::at(directory.join(partial_name(&hash)?));
    let stall = state.0.config.upload_stall;
    let size = receive(
        body,
        &partial,
        hash,
        (file_limit.min(room), stall, deadline),
    )
    .await
    .map_err(|error| {
        if room < file_limit && error.body().kind == ErrorKind::TooLarge {
            account_full(account_limit)
        } else {
            error
        }
    })?;
    let now = state.now();
    let recorded = state
        .store(move |store| store.record_blob(account, &hash, size, account_limit, now))
        .await?;
    if let Recorded::Full { used } = recorded {
        tracing::info!(%account, used, size, "a blob would take the Account over its limit");
        return Err(account_full(account_limit));
    }
    if let Err(error) = tokio::fs::rename(partial.path(), &path).await {
        // The row would promise a file that isn't there.
        let _ = state
            .store(move |store| store.forget_blob(account, &hash))
            .await;
        return Err(disk(&error));
    }
    partial.keep();
    tracing::debug!(%account, %hash, size, "a blob was stored");
    Ok(StatusCode::NO_CONTENT)
}

/// Whether `account` holds `hash` and its file is there.
async fn held_on_disk(
    state: &AppState,
    account: AccountId,
    hash: BlobHash,
) -> Result<bool, ApiError> {
    let held = state
        .store(move |store| store.blob_size(account, &hash))
        .await?
        .is_some();
    Ok(held
        && tokio::fs::try_exists(state.0.blobs.path(account, &hash))
            .await
            .unwrap_or(false))
}

/// A name for the file a blob is written to before it is renamed.
fn partial_name(hash: &BlobHash) -> Result<String, ApiError> {
    let bytes = random_id_bytes().map_err(|error| ApiError::internal(&error))?;
    let random = uuid::Builder::from_random_bytes(bytes).into_uuid().simple();
    Ok(format!(".{hash}.{random}.part"))
}

/// The answer to an upload still not whole at its deadline.
fn cut_off() -> ApiError {
    ApiError::invalid(format!(
        "the upload took longer than the {} seconds this server gives one",
        BLOB_DEADLINE.as_secs()
    ))
}

/// Writes the body to `partial` while hashing it, and answers how long it
/// was once it hashes to `hash`.
async fn receive(
    body: Body,
    partial: &Partial,
    hash: BlobHash,
    (limit, stall, deadline): (u64, Duration, Instant),
) -> Result<u64, ApiError> {
    let mut file = File::create(partial.path())
        .await
        .map_err(|error| disk(&error))?;
    let mut hasher = BlobHasher::new();
    let mut size: u64 = 0;
    let mut stream = body.into_data_stream();
    // Each chunk must come within `stall` of the one before, and the last
    // by `deadline`.
    while let Some(chunk) = timeout_at(deadline.min(Instant::now() + stall), stream.next())
        .await
        .map_err(|_| {
            if Instant::now() >= deadline {
                cut_off()
            } else {
                ApiError::invalid(format!(
                    "the upload stalled: nothing arrived for {} seconds",
                    stall.as_secs().max(1)
                ))
            }
        })?
    {
        let chunk = chunk.map_err(|error| {
            ApiError::invalid(format!("the upload broke off before it was whole: {error}"))
        })?;
        size = size.saturating_add(chunk.len() as u64);
        if size > limit {
            return Err(too_large(size, limit));
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|error| disk(&error))?;
    }
    file.flush().await.map_err(|error| disk(&error))?;
    file.sync_all().await.map_err(|error| disk(&error))?;
    let actual = hasher.finish();
    if actual == hash {
        Ok(size)
    } else {
        Err(ApiError::invalid(format!(
            "the bytes hash to {actual}, not to {hash}"
        )))
    }
}

#[derive(Deserialize)]
pub(super) struct BlobQuery {
    task: Option<String>,
}

/// `GET /v1/blobs/{hash}`: the bytes of a blob the Account holds.
pub(super) async fn get_blob(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(hash): Path<String>,
    Query(query): Query<BlobQuery>,
) -> Result<Response, ApiError> {
    let hash: BlobHash = hash.parse().map_err(|_| invalid_hash())?;
    let account = signed_in.owner.account.id;
    let holder = if state
        .store(move |store| store.blob_size(account, &hash))
        .await?
        .is_some()
    {
        account
    } else if let Some(task) = query.task {
        let task: Uuid = task
            .parse()
            .map_err(|_| ApiError::invalid("that isn't a Task id"))?;
        state
            .store(move |store| store.shared_blob_owner(account, task, &hash))
            .await?
            .ok_or_else(not_held)?
    } else {
        return Err(not_held());
    };
    let file = match File::open(state.0.blobs.path(holder, &hash)).await {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            tracing::warn!(%account, %hash, "a blob the database holds has no file");
            return Err(not_held());
        }
        Err(error) => return Err(disk(&error)),
    };
    let length = file.metadata().await.map_err(|error| disk(&error))?.len();
    let mut response = Response::new(crate::blobs::body_of(file));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    Ok(response)
}

/// `POST /v1/blobs/missing`: which of the hashes the Account lacks, in the
/// order asked, each once.
pub(super) async fn missing_blobs(
    State(state): State<AppState>,
    signed_in: Authenticated,
    JsonBody(asked): JsonBody<BlobList>,
) -> Result<Json<BlobList>, ApiError> {
    if asked.hashes.len() > MAX_MISSING {
        return Err(ApiError::invalid(format!(
            "ask about at most {MAX_MISSING} blobs at a time"
        )));
    }
    let account = signed_in.owner.account.id;
    let hashes = asked.hashes;
    let to_check = hashes.clone();
    let held = state
        .store(move |store| store.blobs_held(account, &to_check))
        .await?;
    let mut asked_before = HashSet::new();
    let mut missing = Vec::new();
    for hash in hashes {
        if !asked_before.insert(hash) {
            continue;
        }
        let on_disk = held.contains(&hash)
            && tokio::fs::try_exists(state.0.blobs.path(account, &hash))
                .await
                .unwrap_or(false);
        if !on_disk {
            missing.push(hash);
        }
    }
    Ok(Json(BlobList { hashes: missing }))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use axum::body::{Body, Bytes};
    use futures_util::{StreamExt as _, stream};
    use tokio::time::Instant;

    use super::{partial_name, receive};
    use crate::blobs::Partial;

    #[tokio::test]
    async fn an_upload_that_keeps_trickling_in_is_cut_off_at_its_deadline() {
        // A chunk every 20 ms, well inside the stall window, without end.
        let endless = stream::repeat_with(|| Ok::<_, std::io::Error>(Bytes::from_static(b"x")))
            .then(|chunk| async {
                tokio::time::sleep(Duration::from_millis(20)).await;
                chunk
            });
        let hash = "0".repeat(64).parse().unwrap();
        let partial = Partial::at(std::env::temp_dir().join(partial_name(&hash).unwrap()));
        let deadline = Instant::now() + Duration::from_millis(200);
        let read = tokio::time::timeout(
            Duration::from_secs(10),
            receive(
                Body::from_stream(endless),
                &partial,
                hash,
                (u64::MAX, Duration::from_secs(5), deadline),
            ),
        )
        .await
        .expect("the deadline should end the upload");
        let error = read.unwrap_err();
        assert!(error.body().message.contains("took longer"), "{error:?}");
    }
}
