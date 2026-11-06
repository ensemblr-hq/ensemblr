//! Published copies of a Task (ADR 0095, 0098): building one from the
//! Task's history and Scratch, rendering and encrypting it, putting it on
//! the Sync server, and listing and removing the Account's copies.
//!
//! - `draft` is the pure part: from the history's entries to the copy's.
//! - [`publish`] picks the copy's id, derives its key from the Account key,
//!   reads the history and the Scratch files now, seals and uploads the
//!   files, then renders the page, seals it and posts it. Turns sent later
//!   reach no copy.
//! - [`copies`] and [`unpublish`] ask the server, and answer with the Task's
//!   copies, newest first, each with the address a browser opens: the
//!   page's address, `#`, and the key, which the server never sees.

mod draft;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use concierge_core::TaskId;
use concierge_protocol::{Entry, Failure, FailureKind, PublishedCopy, TaskStatus};
use concierge_published::{CopyPage, Preview, reader_document};
use concierge_store::Thing;
use ensemblr_crypto::{AccountKey, PublishedKey, published_key};
use ensemblr_sync::client::{ServerAddress, SyncError};
use ensemblr_sync::wire::{
    MAX_PUBLISHED_DOCUMENT, PublishedCopy as Copy, PublishedCopyInfo, PublishedUpload,
    PublishedUploadFile, published_page_path,
};

use crate::account::{LOCKED, explain};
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

/// How many random bytes a copy's id holds (ADR 0095).
const ID_BYTES: usize = 32;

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
    let keys = server
        .keys
        .clone()
        .ok_or_else(|| Failure::new(FailureKind::SyncServer, LOCKED))?;
    let (id, key) = new_copy(keys.key())?;
    let history = whole_history(registry, task).await?;
    let scratch = shared.layout.scratch(task);
    let drafted = draft::draft(&history, &scratch);
    let wanted = drafted.wanted.clone();
    let staged = files::stage(shared, &server, &scratch, wanted, (&id, &key))
        .await
        .map_err(|error| server_failure(&server, &error))?;
    let previews: Vec<Preview> = staged
        .iter()
        .flatten()
        .map(|staged| staged.preview.clone())
        .collect();
    let found = staged
        .into_iter()
        .map(|staged| staged.map(|staged| staged.file))
        .collect();
    let (entries, files) = draft::finish(drafted, found);
    let copy = Copy {
        task: task.uuid(),
        title: summary.title.map(|title| title.as_str().to_owned()),
        working,
        entries,
        files,
    };
    let upload = seal(&copy, &previews, &id, &key, now())?;
    server
        .client
        .publish(&server.token, &upload)
        .await
        .map_err(|error| server_failure(&server, &error))?;
    list(&server, task).await
}

/// A new copy's id, 32 random bytes in URL-safe base64, and its key.
fn new_copy(account: &AccountKey) -> Result<(String, PublishedKey), Failure> {
    let mut bytes = [0_u8; ID_BYTES];
    getrandom::fill(&mut bytes).map_err(|error| {
        Failure::new(
            FailureKind::Internal,
            format!("Couldn't make the copy's id. ({error})"),
        )
    })?;
    Ok((
        URL_SAFE_NO_PAD.encode(bytes),
        published_key(account, &bytes),
    ))
}

/// The key of the copy `id`, as every Machine of the Account derives it.
/// `None` for an id that isn't one this Machine could have made.
fn key_of(account: &AccountKey, id: &str) -> Option<PublishedKey> {
    let bytes = URL_SAFE_NO_PAD.decode(id).ok()?;
    (bytes.len() == ID_BYTES).then(|| published_key(account, &bytes))
}

/// The page of `copy` rendered and sealed under `key`, with the blobs of its
/// files, as the server takes it.
fn seal(
    copy: &Copy,
    previews: &[Preview],
    id: &str,
    key: &PublishedKey,
    published: i64,
) -> Result<PublishedUpload, Failure> {
    let document = reader_document(&CopyPage {
        published,
        copy,
        previews,
    });
    let sealed = key
        .seal_document(id, document.as_bytes())
        .map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("Couldn't encrypt the copy. ({error})"),
            )
        })?;
    if sealed.len() > MAX_PUBLISHED_DOCUMENT {
        return Err(Failure::new(FailureKind::InvalidRequest, TOO_LONG));
    }
    let files = copy
        .files
        .iter()
        .zip(0_u32..)
        .filter_map(|(file, number)| file.blob.map(|blob| PublishedUploadFile { number, blob }))
        .collect();
    Ok(PublishedUpload {
        id: id.to_owned(),
        task: copy.task,
        document: STANDARD.encode(sealed),
        files,
    })
}

/// Now, in milliseconds since the Unix epoch, for the page's date.
fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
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

/// The Task's copies as the server lists them, newest first.
async fn list(server: &ServerSession, task: TaskId) -> Result<Vec<PublishedCopy>, Failure> {
    let listed = server
        .client
        .published_copies(&server.token, task.uuid())
        .await
        .map_err(|error| server_failure(server, &error))?;
    let Some(keys) = server.keys.clone() else {
        return Err(Failure::new(FailureKind::SyncServer, LOCKED));
    };
    let mut copies: Vec<PublishedCopy> = listed
        .copies
        .into_iter()
        .filter_map(|info| copy_of(server.client.address(), keys.key(), info))
        .collect();
    copies.sort_by_key(|copy| std::cmp::Reverse(copy.published));
    Ok(copies)
}

/// `info` as the clients see it, with the address a browser opens: the one
/// the server names, or its own address with the copy's page after it, then
/// `#` and the copy's key. `None` for a copy whose id isn't one this
/// Account could have made, which no address opens.
fn copy_of(
    server: &ServerAddress,
    account: &AccountKey,
    info: PublishedCopyInfo,
) -> Option<PublishedCopy> {
    let Some(key) = key_of(account, &info.id) else {
        tracing::warn!(id = %info.id, "the Sync server lists a Published copy whose id this Machine can't make a key for");
        return None;
    };
    let page = info
        .url
        .unwrap_or_else(|| format!("{server}{}", published_page_path(&info.id)));
    Some(PublishedCopy {
        url: format!("{page}#{}", key.to_base64url()),
        published: u64::try_from(info.published).unwrap_or(0),
        id: info.id,
    })
}

fn server_failure(server: &ServerSession, error: &SyncError) -> Failure {
    Failure::new(
        FailureKind::SyncServer,
        explain(error, server.client.address()),
    )
}

#[cfg(test)]
mod tests {
    use ensemblr_crypto::{AccountKey, PublishedKey};
    use ensemblr_sync::client::ServerAddress;
    use ensemblr_sync::wire::PublishedCopyInfo;

    use super::{copy_of, key_of, new_copy};

    fn server() -> ServerAddress {
        ServerAddress::parse("https://sync.example.com/").unwrap()
    }

    fn account() -> AccountKey {
        AccountKey::from_bytes([5; 32])
    }

    fn info(id: &str, url: Option<&str>) -> PublishedCopyInfo {
        PublishedCopyInfo {
            id: id.to_owned(),
            url: url.map(str::to_owned),
            published: 7,
        }
    }

    #[test]
    fn a_server_that_names_no_address_gets_the_one_this_machine_signed_in_at() {
        let (id, key) = new_copy(&account()).unwrap();

        let copy = copy_of(&server(), &account(), info(&id, None)).unwrap();

        assert_eq!(
            copy.url,
            format!("https://sync.example.com/p/{id}#{}", key.to_base64url())
        );
        assert_eq!(copy.published, 7);
    }

    #[test]
    fn the_address_the_server_names_wins_and_gets_the_key() {
        let (id, key) = new_copy(&account()).unwrap();
        let named = format!("https://public.example.org/p/{id}");

        let copy = copy_of(&server(), &account(), info(&id, Some(&named))).unwrap();

        assert_eq!(copy.url, format!("{named}#{}", key.to_base64url()));
    }

    #[test]
    fn the_same_address_comes_again_from_the_id_and_only_from_the_same_account() {
        let (id, key) = new_copy(&account()).unwrap();

        assert_eq!(id.len(), 43);
        assert_eq!(key_of(&account(), &id).unwrap(), key);
        assert_ne!(key_of(&AccountKey::from_bytes([6; 32]), &id).unwrap(), key);
        let first = copy_of(&server(), &account(), info(&id, None)).unwrap();
        let again = copy_of(&server(), &account(), info(&id, None)).unwrap();
        assert_eq!(first, again);
        let fragment = first.url.split_once('#').unwrap().1;
        assert_eq!(PublishedKey::from_base64url(fragment).unwrap(), key);
    }

    #[test]
    fn two_copies_get_different_ids_and_keys() {
        let (first, first_key) = new_copy(&account()).unwrap();
        let (second, second_key) = new_copy(&account()).unwrap();

        assert_ne!(first, second);
        assert_ne!(first_key, second_key);
    }

    #[test]
    fn an_id_this_account_could_not_have_made_gets_no_address() {
        assert!(copy_of(&server(), &account(), info("abc", None)).is_none());
    }
}
