//! The app's side of the shared memory: the Memory pane's requests and its
//! subscription, which hears the whole list again after every change.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ensemblr_core::ProjectId;
use ensemblr_core::memory::{MemoryPlace, SavedBy};
use ensemblr_protocol::{
    Failure, MemoryFailure, MemoryGroup, MemoryInfo, MemoryList, MemoryRequest, MemoryResponse,
    MemoryUpdate, RequestId, Response, Update,
};

use super::{Refused, Replaces};
use crate::outbox::{ConnectionId, Follower, Subscriber};
use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;
use crate::workspaces::internal;

/// The subscriptions to the list.
#[derive(Debug, Default)]
pub(crate) struct Feed {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    followers: Vec<Follower>,
    /// A flush is planned.
    planned: bool,
}

/// A Project of this Machine, as a group of the list names it.
struct Here {
    id: ProjectId,
    name: String,
    origin: Option<String>,
}

/// Answers `request` against `shared`'s memory; a subscription goes through
/// [`subscribe`].
///
/// # Errors
///
/// [`Failure::Memory`] for a memory that is gone or a save that is refused,
/// [`Failure::Internal`] for a store that fails.
pub(crate) fn answer(shared: &Arc<Shared>, request: MemoryRequest) -> Result<Response, Failure> {
    let answer = match request {
        MemoryRequest::Subscribe => return Err(Failure::Unsupported),
        MemoryRequest::Read { id } => MemoryResponse::Memory {
            memory: shared
                .state
                .store()
                .read(|sql| super::find(sql, id))
                .map_err(|error| internal(&error))?
                .ok_or(Failure::Memory(MemoryFailure::Gone))?,
        },
        MemoryRequest::Save {
            place,
            draft,
            replaces,
        } => {
            let by = SavedBy::User {
                at: chrono::Utc::now().timestamp_millis(),
            };
            let saved = super::save(shared, place, draft, &Replaces::User(replaces), by)
                .map_err(failure)?;
            MemoryResponse::Saved { id: saved.id }
        }
        MemoryRequest::Move { ids, to } => done(super::relocate(shared, &ids, &to))?,
        MemoryRequest::Delete { id } => done(super::delete(shared, id, None))?,
    };
    Ok(Response::Memory(answer))
}

/// `Done` for a write that went through, else its failure.
fn done(written: Result<(), Refused>) -> Result<MemoryResponse, Failure> {
    written.map(|()| MemoryResponse::Done).map_err(failure)
}

/// What a `refused` write tells the app.
fn failure(refused: Refused) -> Failure {
    Failure::Memory(match refused {
        Refused::NotHere(_) => MemoryFailure::Gone,
        Refused::Invalid(problem) => MemoryFailure::Invalid { problem },
        Refused::Secret => MemoryFailure::Secret,
        Refused::InUse(_) => return internal(&"the user's save checked its name"),
        Refused::Store(error) => return internal(&error),
    })
}

/// Subscribes `subscriber` to the list of `shared`, answering with it as it
/// is now.
///
/// # Errors
///
/// [`Failure::Internal`] when the store can't be read.
pub(crate) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Result<Response, Failure> {
    let here = projects_here(shared);
    let mut inner = lock(&shared.memory.inner);
    let list = list(shared, &here).map_err(|error| internal(&error))?;
    inner.followers.push(Follower {
        subscriber,
        dirty: false,
    });
    Ok(Response::Memory(MemoryResponse::Subscribed { list }))
}

/// Ends `subscription` on `connection`, if it follows the list. Returns
/// whether it did.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let mut inner = lock(&shared.memory.inner);
    let at = inner
        .followers
        .iter()
        .position(|follower| follower.subscriber.is(connection, subscription));
    at.map(|at| inner.followers.remove(at)).is_some()
}

/// Ends every subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    lock(&shared.memory.inner)
        .followers
        .retain(|follower| follower.subscriber.connection() != connection);
}

/// Sends every follower the list again, a frame from now.
pub(super) fn changed(shared: &Arc<Shared>) {
    let mut inner = lock(&shared.memory.inner);
    for follower in &mut inner.followers {
        follower.dirty = true;
    }
    plan(shared, &mut inner);
}

/// Plans one flush a frame from now, unless one is planned or nobody waits
/// for one.
fn plan(shared: &Arc<Shared>, inner: &mut Inner) {
    let waiting = inner.followers.iter().any(|follower| follower.dirty);
    crate::outbox::plan_once(
        Arc::downgrade(shared),
        crate::hub::FRAME,
        (&mut inner.planned, waiting),
        flush,
    );
}

/// Sends the list to every follower that hasn't heard it; a full queue tries
/// again at the next flush, and a gone one is forgotten.
fn flush(shared: &Arc<Shared>) {
    let here = projects_here(shared);
    let mut inner = lock(&shared.memory.inner);
    inner.planned = false;
    match list(shared, &here) {
        Ok(list) => inner.followers.retain_mut(|follower| {
            follower.retell(|| Update::Memory(MemoryUpdate::Changed { list: list.clone() }))
        }),
        Err(error) => {
            tracing::warn!(%error, "couldn't read the memories to send them");
            return;
        }
    }
    plan(shared, &mut inner);
}

/// Every memory without its text, grouped by place: all repositories, then
/// repositories, Projects and Unfiled folders, each by its name among the
/// Projects `here`.
fn list(shared: &Shared, here: &[Here]) -> Result<MemoryList, StoreError> {
    let memories = super::read(shared, None)?;
    let mut groups: Vec<MemoryGroup> = Vec::new();
    for memory in memories {
        let row = MemoryInfo {
            id: memory.id,
            name: memory.draft.name,
            kind: memory.draft.kind,
            description: memory.draft.description,
            by: memory.by,
        };
        match groups.iter_mut().find(|group| group.place == memory.place) {
            Some(group) => group.rows.push(row),
            None => groups.push(MemoryGroup {
                projects: of(&memory.place, here).map(|held| held.id).collect(),
                place: memory.place,
                rows: vec![row],
            }),
        }
    }
    groups.sort_by_cached_key(|group| order(group, here));
    Ok(MemoryList { groups })
}

/// Where `group` stands in the list, named by its Project among `here`.
fn order(group: &MemoryGroup, here: &[Here]) -> (u8, String) {
    let name = of(&group.place, here).next().map(|held| held.name.clone());
    match &group.place {
        MemoryPlace::All => (0, String::new()),
        MemoryPlace::Repository { origin } => (1, name.unwrap_or_else(|| origin.clone())),
        MemoryPlace::Project { project } => (2, name.unwrap_or_else(|| project.to_string())),
        MemoryPlace::Unfiled { folder } => (3, folder.clone()),
    }
}

/// The Projects of `here` that `place` belongs to.
fn of<'a>(place: &'a MemoryPlace, here: &'a [Here]) -> impl Iterator<Item = &'a Here> {
    here.iter().filter(move |project| match place {
        MemoryPlace::Repository { origin } => project.origin.as_ref() == Some(origin),
        MemoryPlace::Project { project: id } => project.id == *id,
        MemoryPlace::All | MemoryPlace::Unfiled { .. } => false,
    })
}

/// This Machine's Projects with their `origin`s. It asks git of each, so it is
/// read before the feed's lock is taken.
fn projects_here(shared: &Shared) -> Vec<Here> {
    let projects: Vec<(ProjectId, String, PathBuf)> = shared
        .state
        .records()
        .projects
        .values()
        .map(|entry| {
            let project = &entry.project;
            (
                project.id,
                project.name.to_string(),
                entry.place.path.clone(),
            )
        })
        .collect();
    projects
        .into_iter()
        .map(|(id, name, path)| Here {
            id,
            name,
            origin: crate::projects::origin_key_of(&path),
        })
        .collect()
}
