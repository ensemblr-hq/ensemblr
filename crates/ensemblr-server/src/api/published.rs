//! `POST`, `GET /v1/published` and `DELETE /v1/published/{id}`: Published
//! copies (ADR 0095, 0098). A copy arrives encrypted; the server keeps its
//! bytes and names its files' blobs, and reads neither.

use std::collections::HashSet;

use axum::Json;
use axum::extract::{FromRequest as _, Path, Query, Request, State};
use axum::http::StatusCode;
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ensemblr_event::BlobHash;
use ensemblr_sync::wire::{
    ErrorKind, MAX_PUBLISHED_DOCUMENT, PUBLISHED_ID_LENGTH, PublishedCopies, PublishedCopyInfo,
    PublishedUpload, published_page_path,
};
use serde::Deserialize;

use super::extract::{Authenticated, JsonBody};
use super::{ApiError, AppState};
use crate::config::PublishedAudience;
use crate::store::{NewCopy, Publishing};
use crate::uploads::BODY_DEADLINE;

/// The fewest bytes an encrypted page holds: a nonce and a tag.
const MIN_DOCUMENT: usize = 12 + 16;

/// `POST /v1/published`: keeps a copy of a Task and answers its address.
pub(super) async fn publish(
    State(state): State<AppState>,
    signed_in: Authenticated,
    request: Request,
) -> Result<Json<PublishedCopyInfo>, ApiError> {
    if state.0.config.published.open_to == PublishedAudience::Nobody {
        return Err(ApiError::new(
            ErrorKind::NotAllowed,
            "Publishing is turned off on this server.",
        ));
    }
    let account = signed_in.owner.account.id;
    let _batch = state
        .0
        .batches
        .start(account)
        .await
        .map_err(|error| ApiError::internal(&error))?;
    let _body = state
        .0
        .bodies
        .acquire()
        .await
        .map_err(|error| ApiError::internal(&error))?;
    let JsonBody(upload) = tokio::time::timeout(
        BODY_DEADLINE,
        JsonBody::<PublishedUpload>::from_request(request, &state),
    )
    .await
    .map_err(|_| ApiError::invalid("the body didn't arrive within 300 seconds"))??;
    check_id(&upload.id)?;
    let document = STANDARD
        .decode(&upload.document)
        .map_err(|_| ApiError::invalid("the document isn't base64"))?;
    if !(MIN_DOCUMENT..=MAX_PUBLISHED_DOCUMENT).contains(&document.len()) {
        return Err(ApiError::invalid(format!(
            "an encrypted page holds {MIN_DOCUMENT} to {MAX_PUBLISHED_DOCUMENT} bytes"
        )));
    }
    let blobs = named_blobs(&upload)?;
    let now = state.now();
    let limit = state.0.config.limits.account.as_u64();
    let (id, task) = (upload.id, upload.task);
    let new = NewCopy {
        id: id.clone(),
        account,
        task,
        document,
        blobs,
        now,
    };
    match state.store(move |store| store.publish(&new, limit)).await? {
        Publishing::Made => {
            tracing::info!(%account, %task, "a Task was published");
            Ok(Json(info(&state, id, now)))
        }
        Publishing::TaskRemoved => Err(ApiError::new(
            ErrorKind::NotAllowed,
            "This Task was removed from the server, so it can't be published.",
        )),
        Publishing::Taken => Err(ApiError::invalid(
            "a Published copy already has this id: choose another",
        )),
        Publishing::MissingBlob(number) => Err(ApiError::invalid(format!(
            "file {number} names a blob this Account doesn't hold: upload it first"
        ))),
        Publishing::Full => Err(ApiError::new(
            ErrorKind::AccountFull,
            format!("publishing this copy would take this Account over its limit of {limit} bytes"),
        )),
    }
}

/// Refuses an id that isn't 32 bytes in URL-safe base64.
fn check_id(id: &str) -> Result<(), ApiError> {
    let decoded = URL_SAFE_NO_PAD.decode(id).ok();
    if id.len() == PUBLISHED_ID_LENGTH && decoded.is_some_and(|bytes| bytes.len() == 32) {
        Ok(())
    } else {
        Err(ApiError::invalid(
            "a Published copy's id is 32 random bytes in URL-safe base64",
        ))
    }
}

/// The blob of each file, by its number, refusing a number given twice.
fn named_blobs(upload: &PublishedUpload) -> Result<Vec<(u32, BlobHash)>, ApiError> {
    let mut numbers = HashSet::new();
    upload
        .files
        .iter()
        .map(|file| {
            if numbers.insert(file.number) {
                Ok((file.number, file.blob))
            } else {
                Err(ApiError::invalid(format!(
                    "the copy lists file {} twice",
                    file.number
                )))
            }
        })
        .collect()
}

/// The copy's address without its key, which only the Machine knows.
fn info(state: &AppState, id: String, published: i64) -> PublishedCopyInfo {
    let url = state.0.config.address.as_ref().map(|address| {
        format!(
            "{}{}",
            address.trim_end_matches('/'),
            published_page_path(&id)
        )
    });
    PublishedCopyInfo { id, url, published }
}

#[derive(Deserialize)]
pub(super) struct ListQuery {
    task: Option<String>,
}

/// `GET /v1/published?task=`: the Account's copies of a Task, newest first.
pub(super) async fn list(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Query(query): Query<ListQuery>,
) -> Result<Json<PublishedCopies>, ApiError> {
    let task = query
        .task
        .ok_or_else(|| ApiError::invalid("say which Task: ?task=<id>"))?
        .parse()
        .map_err(|_| ApiError::invalid("that isn't a Task id"))?;
    let account = signed_in.owner.account.id;
    let rows = state
        .store(move |store| store.copies_of(account, task))
        .await?;
    let copies = rows
        .into_iter()
        .map(|row| info(&state, row.id, row.published))
        .collect();
    Ok(Json(PublishedCopies { copies }))
}

/// `DELETE /v1/published/{id}`: removes one of the Account's copies and the
/// files nothing else names.
pub(super) async fn unpublish(
    State(state): State<AppState>,
    signed_in: Authenticated,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let account = signed_in.owner.account.id;
    let files = state.0.blobs.clone();
    let removed = state
        .store(move |store| {
            let freed = store.unpublish(Some(account), &id)?;
            if let Some(freed) = &freed {
                store.remove_freed_files(&files, freed);
            }
            Ok(freed.is_some())
        })
        .await?;
    if removed {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::new(
            ErrorKind::NotFound,
            "this Account has no Published copy with that id",
        ))
    }
}
