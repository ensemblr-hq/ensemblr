//! `POST`, `GET /v1/published` and `DELETE /v1/published/{id}`: Published
//! copies (ADR 0095).

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use concierge_event::BlobHash;
use concierge_sync::wire::{
    ErrorKind, PublishedCopies, PublishedCopy, PublishedCopyInfo, PublishedEntryKind,
    published_page_path,
};
use serde::Deserialize;

use super::extract::{Authenticated, JsonBody};
use super::{ApiError, AppState};
use crate::config::PublishedAudience;
use crate::secret::new_page_id;
use crate::store::{NewCopy, Publishing};

/// `POST /v1/published`: keeps a copy of a Task and answers its address.
pub(super) async fn publish(
    State(state): State<AppState>,
    signed_in: Authenticated,
    JsonBody(copy): JsonBody<PublishedCopy>,
) -> Result<Json<PublishedCopyInfo>, ApiError> {
    if state.0.config.published.open_to == PublishedAudience::Nobody {
        return Err(ApiError::new(
            ErrorKind::NotAllowed,
            "Publishing is turned off on this server.",
        ));
    }
    check_outputs(&copy)?;
    let document = serde_json::to_string(&copy).map_err(|error| ApiError::internal(&error))?;
    let blobs = named_blobs(&copy)?;
    let id = new_page_id().map_err(|error| ApiError::internal(&error))?;
    let account = signed_in.owner.account.id;
    let now = state.now();
    let limit = state.0.config.limits.account.as_u64();
    let new = NewCopy {
        id: id.clone(),
        account,
        task: copy.task,
        title: copy.title,
        document,
        blobs,
        now,
    };
    match state.store(move |store| store.publish(&new, limit)).await? {
        Publishing::Made => {
            tracing::info!(%account, task = %copy.task, "a Task was published");
            Ok(Json(info(&state, id, now)))
        }
        Publishing::TaskRemoved => Err(ApiError::new(
            ErrorKind::NotAllowed,
            "This Task was removed from the server, so it can't be published.",
        )),
        Publishing::MissingBlob(path) => Err(ApiError::invalid(format!(
            "the file {path} names a blob this Account doesn't hold: upload it first"
        ))),
        Publishing::Full => Err(ApiError::new(
            ErrorKind::AccountFull,
            format!("publishing this copy would take this Account over its limit of {limit} bytes"),
        )),
    }
}

/// Refuses an Output that names a file the copy doesn't list.
fn check_outputs(copy: &PublishedCopy) -> Result<(), ApiError> {
    for entry in &copy.entries {
        if let PublishedEntryKind::Output { file, .. } = &entry.kind
            && usize::try_from(*file).map_or(true, |file| file >= copy.files.len())
        {
            return Err(ApiError::invalid(format!(
                "an Output names file {file}, but the copy lists {} files",
                copy.files.len()
            )));
        }
    }
    Ok(())
}

/// The blob of each file that has one, with the file's place and path.
fn named_blobs(copy: &PublishedCopy) -> Result<Vec<(u32, BlobHash, String)>, ApiError> {
    copy.files
        .iter()
        .enumerate()
        .filter_map(|(number, file)| {
            file.blob.map(|blob| {
                u32::try_from(number)
                    .map(|number| (number, blob, file.path.clone()))
                    .map_err(|_| ApiError::invalid("the copy lists too many files"))
            })
        })
        .collect()
}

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
