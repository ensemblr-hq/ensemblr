//! A Workspace's todos, the Checks tab's "Your todos": events, like the
//! comments, so another Machine carries them on.

use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::review::todo::TODO_MAX;
use ensemblr_core::review::{ReviewEvent, TodoId};
use ensemblr_protocol::{Failure, Response, ReviewFailure, ReviewRequest, ReviewResponse};

use crate::shared::Shared;

/// `AddTodo`, `SetTodoDone` and `RemoveTodo`; anything else is
/// `Unsupported`.
pub(super) async fn handle(
    shared: &Arc<Shared>,
    request: ReviewRequest,
) -> Result<Response, Failure> {
    match request {
        ReviewRequest::AddTodo { workspace, text } => {
            super::known(shared, workspace)?;
            super::checked(&text, TODO_MAX)?;
            let todo = TodoId::from_uuid(uuid::Uuid::now_v7());
            super::write(shared, workspace, ReviewEvent::TodoAdded { todo, text })?;
            super::put(shared, workspace).await;
            Ok(Response::Review(ReviewResponse::TodoAdded { todo }))
        }
        ReviewRequest::SetTodoDone {
            workspace,
            todo,
            done,
        } => {
            exists(shared, workspace, todo)?;
            super::write(shared, workspace, ReviewEvent::TodoToggled { todo, done })?;
            super::put(shared, workspace).await;
            Ok(Response::Done)
        }
        ReviewRequest::RemoveTodo { workspace, todo } => {
            exists(shared, workspace, todo)?;
            super::write(shared, workspace, ReviewEvent::TodoRemoved { todo })?;
            super::put(shared, workspace).await;
            Ok(Response::Done)
        }
        _ => Err(Failure::Unsupported),
    }
}

/// Fails unless `workspace` has `todo`.
fn exists(shared: &Shared, workspace: WorkspaceId, todo: TodoId) -> Result<(), Failure> {
    super::known(shared, workspace)?;
    let known = shared.review.records.read(workspace, |state| {
        state.todos.iter().any(|known| known.id == todo)
    });
    if known {
        Ok(())
    } else {
        Err(Failure::Review(ReviewFailure::UnknownTodo { todo }))
    }
}
