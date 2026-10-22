//! Published copies of a Task (ADR 0095): building one from the Task's
//! history and Scratch, putting it on the Sync server, and listing and
//! removing the Account's copies.
//!
//! - `draft` is the pure part: from the history's entries to the copy's.
//! - [`publish`] reads the history and the Scratch files now, uploads the
//!   files as blobs and posts the copy. Turns sent later reach no copy.
//! - [`copies`] and [`unpublish`] ask the server, and answer with the Task's
//!   copies, newest first, each with the address a browser opens.

mod draft;

use concierge_core::TaskId;
use concierge_protocol::{Entry, Failure, FailureKind, PublishedCopy, TaskStatus};
use concierge_store::Thing;
use concierge_sync::client::{ServerAddress, SyncError};
use concierge_sync::wire::{
    MAX_PUBLISHED_BODY, PublishedCopy as Copy, PublishedCopyInfo, published_page_path,
};

use crate::account::explain;
use crate::registry::{Registry, internal, unknown_task};
use crate::sync::{self, ServerSession, files};

/// The most entries of a Task's history one copy reads, which keeps a Task
/// with an endless history from filling this Machine's memory.
const MAX_ENTRIES: usize = 100_000;

/// How many entries of the history one page asks for.
const PAGE: u32 = 500;

/// What publishing a Task that is on no Sync server says.
const NOT_SIGNED_IN: &str = "Sign this Machine in to a Sync server in Settings to publish. A new \
    Task reaches its Account's server with its first message.";

/// What a history too long for a copy says.
const TOO_LONG: &str = "This Task's history is too long to publish.";

/// Publishes `task` as a new copy: its history as it stands now, and its
/// Outputs in the Scratch. Returns the Task's copies afterwards, the new one
/// first.
///
/// # Errors
///
/// A [`Failure`] saying why not: this Machine isn't signed in, the Task is
/// unknown, the history is too long, or the server refuses or can't be
/// reached.
pub(crate) async fn publish(
    registry: &Registry,
    task: TaskId,
) -> Result<Vec<PublishedCopy>, Failure> {
    let shared = &registry.shared;
    let server = signed_in(registry, task)?;
    let summary = shared
        .store
        .read(move |reader| reader.task(task))
        .await
        .map_err(|error| internal(&error))?
        .ok_or_else(|| unknown_task(task))?;
    let working = matches!(
        shared.status(task),
        TaskStatus::Working
            | TaskStatus::AwaitingApproval
            | TaskStatus::AwaitingAnswer
            | TaskStatus::Elsewhere { .. }
    );
    let history = whole_history(registry, task).await?;
    let scratch = shared.layout.scratch(task);
    let drafted = draft::draft(&history, &scratch);
    let wanted = drafted.wanted.clone();
    let found = files::stage(shared, &server, &scratch, wanted)
        .await
        .map_err(|error| server_failure(&server, &error))?;
    let (entries, files) = draft::finish(drafted, found);
    let copy = Copy {
        task,
        title: summary.title.map(|title| title.as_str().to_owned()),
        working,
        entries,
        files,
    };
    if too_long(&copy) {
        return Err(Failure::new(FailureKind::InvalidRequest, TOO_LONG));
    }
    server
        .client
        .publish(&server.token, &copy)
        .await
        .map_err(|error| server_failure(&server, &error))?;
    list(&server, task).await
}

/// The Task's copies on the Sync server, newest first. None when this
/// Machine isn't signed in.
///
/// # Errors
///
/// A [`Failure`] when the server refuses or can't be reached.
pub(crate) async fn copies(
    registry: &Registry,
    task: TaskId,
) -> Result<Vec<PublishedCopy>, Failure> {
    match sync::session_for(&registry.shared, &Thing::Task(task)) {
        Some(server) => list(&server, task).await,
        None => Ok(Vec::new()),
    }
}

/// Removes the copy `id` and its files from the Sync server, and returns the
/// Task's copies left.
///
/// # Errors
///
/// A [`Failure`] when this Machine isn't signed in, or the server refuses or
/// can't be reached.
pub(crate) async fn unpublish(
    registry: &Registry,
    task: TaskId,
    id: &str,
) -> Result<Vec<PublishedCopy>, Failure> {
    let server = signed_in(registry, task)?;
    server
        .client
        .unpublish(&server.token, id)
        .await
        .map_err(|error| server_failure(&server, &error))?;
    list(&server, task).await
}

/// The session of the Account `task` lives in, or what a Task on This
/// Machine only, or in an Account this Machine left, fails with.
fn signed_in(registry: &Registry, task: TaskId) -> Result<ServerSession, Failure> {
    sync::session_for(&registry.shared, &Thing::Task(task))
        .ok_or_else(|| Failure::new(FailureKind::SyncServer, NOT_SIGNED_IN))
}

/// `task`'s whole history, oldest first.
async fn whole_history(registry: &Registry, task: TaskId) -> Result<Vec<Entry>, Failure> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut before = None;
    loop {
        let page = registry.history(task, before, PAGE).await?;
        entries.extend(page.entries);
        if entries.len() > MAX_ENTRIES {
            return Err(Failure::new(FailureKind::InvalidRequest, TOO_LONG));
        }
        match page.older {
            Some(older) => before = Some(older),
            None => break,
        }
    }
    // A page is newest first, and so is the whole as it was collected.
    entries.reverse();
    Ok(entries)
}

/// Whether `copy` is more than the server reads of one.
fn too_long(copy: &Copy) -> bool {
    serde_json::to_vec(copy).map_or(true, |json| json.len() > MAX_PUBLISHED_BODY)
}

/// The Task's copies as the server lists them, newest first.
async fn list(server: &ServerSession, task: TaskId) -> Result<Vec<PublishedCopy>, Failure> {
    let listed = server
        .client
        .published_copies(&server.token, task)
        .await
        .map_err(|error| server_failure(server, &error))?;
    let mut copies: Vec<PublishedCopy> = listed
        .copies
        .into_iter()
        .map(|info| copy_of(server.client.address(), info))
        .collect();
    copies.sort_by_key(|copy| std::cmp::Reverse(copy.published));
    Ok(copies)
}

/// `info` as the clients see it, with the address a browser opens: the one
/// the server names, or its own address with the copy's page after it.
fn copy_of(server: &ServerAddress, info: PublishedCopyInfo) -> PublishedCopy {
    let url = info
        .url
        .unwrap_or_else(|| format!("{server}{}", published_page_path(&info.id)));
    PublishedCopy {
        url,
        published: u64::try_from(info.published).unwrap_or(0),
        id: info.id,
    }
}

fn server_failure(server: &ServerSession, error: &SyncError) -> Failure {
    Failure::new(
        FailureKind::SyncServer,
        explain(error, server.client.address()),
    )
}

#[cfg(test)]
mod tests {
    use concierge_sync::client::ServerAddress;
    use concierge_sync::wire::PublishedCopyInfo;

    use super::copy_of;

    fn server() -> ServerAddress {
        ServerAddress::parse("https://sync.example.com/").unwrap()
    }

    #[test]
    fn a_server_that_names_no_address_gets_the_one_this_machine_signed_in_at() {
        let info = PublishedCopyInfo {
            id: "abc".to_owned(),
            url: None,
            published: 7,
        };

        let copy = copy_of(&server(), info);

        assert_eq!(copy.url, "https://sync.example.com/p/abc");
        assert_eq!(copy.published, 7);
    }

    #[test]
    fn the_address_the_server_names_wins() {
        let info = PublishedCopyInfo {
            id: "abc".to_owned(),
            url: Some("https://public.example.org/p/abc".to_owned()),
            published: 7,
        };

        assert_eq!(
            copy_of(&server(), info).url,
            "https://public.example.org/p/abc"
        );
    }
}
