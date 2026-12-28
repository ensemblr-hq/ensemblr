//! Durable incoming Bridge messages and their acknowledgement tombstones.

use crate::store::{StoreFailure, StoreHandle};
use concierge_core::TaskId;
use concierge_event::{Event, Recorded};
use concierge_protocol::{Failure, FailureKind};
use concierge_store::StoreError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard};

const PREFIX: &str = "ensemblr_message:";

/// A durable entry; a given entry retains identity until its acknowledgement is confirmed.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    #[serde(with = "ensemblr_base::serde_text::id")]
    task: TaskId,
    text: String,
    place: u64,
    acked: bool,
    given: bool,
    #[serde(skip)]
    taken: bool,
}

/// What one write makes of each entry it changes: `None` removes it.
type Changes = Vec<(String, Option<Entry>)>;

/// Durable messages with serialized writes and memory-only delivery claims.
#[derive(Debug)]
pub(crate) struct Messages {
    store: StoreHandle,
    entries: Mutex<BTreeMap<String, Entry>>,
    writes: tokio::sync::Mutex<()>,
    /// Ids whose saved entry can't be read: never overwritten, never taken again.
    unreadable: BTreeSet<String>,
    /// The saved messages couldn't be read at all, so none is accepted until a restart.
    suspended: bool,
    /// Counts the settlements that reached the write lock, for a test to
    /// wait on.
    #[cfg(test)]
    settling: tokio::sync::watch::Sender<usize>,
}

/// Reports whether `id` is a bounded ASCII message identity suitable for durable storage.
pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

/// Why `task` takes no message any more, as `store` has it: it is deleted or
/// archived. `None` while it takes them.
fn gone(store: &StoreHandle, task: TaskId) -> Result<Option<Failure>, StoreFailure> {
    Ok(match store.read_now(|reader| reader.task(task))? {
        None => Some(crate::registry::unknown_task(task)),
        Some(summary) => summary.archived.then(crate::task::archived),
    })
}

impl Messages {
    /// Loads this Machine's pending messages from `store`. A row that can't be
    /// read is set aside under its id; when nothing can be read, acceptance is
    /// suspended. Either way `store` keeps recording what Tasks settle.
    pub(crate) fn load(store: &StoreHandle) -> Self {
        let mut entries = BTreeMap::new();
        let mut unreadable = BTreeSet::new();
        let mut suspended = false;
        match store.read_now(|reader| reader.meta_with_prefix(PREFIX)) {
            Ok(rows) => {
                for (key, value) in rows {
                    let id = key.strip_prefix(PREFIX).unwrap_or(&key).to_owned();
                    match serde_json::from_str(&value) {
                        Ok(entry) => {
                            entries.insert(id, entry);
                        }
                        Err(error) => {
                            tracing::error!(%error, %id, "couldn't read a saved Ensemblr message");
                            unreadable.insert(id);
                        }
                    }
                }
            }
            Err(error) => {
                tracing::error!(%error, "couldn't load durable Ensemblr messages; acceptance disabled");
                suspended = true;
            }
        }
        Self {
            store: store.clone(),
            entries: Mutex::new(entries),
            writes: tokio::sync::Mutex::default(),
            unreadable,
            suspended,
            #[cfg(test)]
            settling: tokio::sync::watch::Sender::default(),
        }
    }

    /// Saves `id`, `task` and `text`, unless `id` is saved already. The inner
    /// error refuses the message for good: `task` is deleted or archived, or
    /// the saved entry of `id` can't be read.
    ///
    /// # Errors
    ///
    /// A [`StoreFailure`] when nothing can be decided now: send it again.
    pub(crate) async fn accept(
        &self,
        id: &str,
        task: TaskId,
        text: String,
    ) -> Result<Result<(), Failure>, StoreFailure> {
        let unwritable = |reason: &str| StoreError::Unwritable {
            reason: reason.to_owned(),
        };
        if !valid_id(id) {
            return Err(unwritable("Invalid Ensemblr message id").into());
        }
        let _write = self.writes.lock().await;
        if self.suspended {
            return Err(unwritable("Ensemblr messages couldn't be loaded").into());
        }
        if self.unreadable.contains(id) {
            return Ok(Err(Failure::new(
                FailureKind::InvalidRequest,
                "Concierge couldn't read its saved copy of this message.",
            )));
        }
        if self.contains(id) {
            return Ok(Ok(()));
        }
        if let Some(refused) = gone(&self.store, task)? {
            return Ok(Err(refused));
        }
        let place = self
            .lock()
            .values()
            .map(|entry| entry.place)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| unwritable("Ensemblr message order exhausted"))?;
        let entry = Entry {
            task,
            text,
            place,
            acked: false,
            given: false,
            taken: false,
        };
        self.save(vec![(id.to_owned(), Some(entry))], Vec::new())
            .await?;
        Ok(Ok(()))
    }

    /// Marks `ids` as acknowledged by Ensemblr and removes settled tombstones.
    pub(crate) async fn confirmed(&self, ids: &[String]) -> Result<(), StoreFailure> {
        let _write = self.writes.lock().await;
        let changes = {
            let entries = self.lock();
            ids.iter()
                .filter_map(|id| {
                    let entry = entries.get(id)?;
                    let kept = (!entry.given).then(|| Entry {
                        acked: true,
                        ..entry.clone()
                    });
                    Some((id.clone(), kept))
                })
                .collect()
        };
        self.save(changes, Vec::new()).await.map(drop)
    }

    /// Claims `ids`, atomically records `events` and settles them, returning recorded history.
    /// A failed write keeps the memory claims until restart.
    pub(crate) async fn settle(
        &self,
        ids: &[String],
        events: Vec<Event>,
    ) -> Result<Vec<Recorded>, StoreFailure> {
        let _write = self.settling().await;
        self.save(self.claim(ids), events).await
    }

    /// Returns the write lock for a settlement. A test hears that one has
    /// come for it, so what the caller read before is already read.
    async fn settling(&self) -> tokio::sync::MutexGuard<'_, ()> {
        #[cfg(test)]
        self.settling.send_modify(|count| *count += 1);
        self.writes.lock().await
    }

    /// Settles every pending message of `task` with what `events` makes of
    /// their texts. No message is accepted between the two, so none of a Task
    /// that `events` deletes or drops the messages of is left behind.
    pub(crate) async fn settle_task(
        &self,
        task: TaskId,
        events: impl FnOnce(&[String]) -> Vec<Event>,
    ) -> Result<Vec<Recorded>, StoreFailure> {
        let _write = self.settling().await;
        let (ids, texts): (Vec<_>, Vec<_>) = self
            .pending(task, |id, entry| (id.to_owned(), entry.text.clone()))
            .into_iter()
            .unzip();
        let events = events(&texts);
        self.save(self.claim(&ids), events).await
    }

    /// Returns every id that Ensemblr has not confirmed, in deterministic order.
    pub(crate) fn unacked(&self) -> Vec<String> {
        self.lock()
            .iter()
            .filter(|(_, entry)| !entry.acked)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Returns pending texts for `task`, including memory claims, in arrival order.
    pub(crate) fn waiting(&self, task: TaskId) -> Vec<String> {
        self.pending(task, |_, entry| entry.text.clone())
    }

    /// Returns pending ids for `task`, including memory claims, in arrival order.
    pub(crate) fn ids(&self, task: TaskId) -> Vec<String> {
        self.pending(task, |id, _| id.to_owned())
    }

    /// Reports whether `task` has an unclaimed pending message.
    pub(crate) fn has_waiting(&self, task: TaskId) -> bool {
        self.lock()
            .values()
            .any(|entry| entry.task == task && !entry.given && !entry.taken)
    }

    /// Returns the Tasks with pending messages, without duplicates.
    pub(crate) fn tasks(&self) -> Vec<TaskId> {
        self.lock()
            .values()
            .filter(|entry| !entry.given)
            .map(|entry| entry.task)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    /// Reports whether `id` is pending or retained as an acknowledgement tombstone.
    pub(crate) fn contains(&self, id: &str) -> bool {
        self.lock().contains_key(id)
    }

    /// Claims the oldest unclaimed message for `task` in memory and returns its id and text.
    pub(crate) fn next(&self, task: TaskId) -> Option<(String, String)> {
        let mut entries = self.lock();
        let (id, entry) = entries
            .iter_mut()
            .filter(|(_, entry)| entry.task == task && !entry.given && !entry.taken)
            .min_by_key(|(_, entry)| entry.place)?;
        entry.taken = true;
        Some((id.clone(), entry.text.clone()))
    }

    /// The entries, for a look that no `await` happens under.
    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Entry>> {
        crate::registry::lock(&self.entries)
    }

    /// `take` of every pending entry for `task`, ordered by the durable arrival counter.
    fn pending<T>(&self, task: TaskId, take: impl Fn(&str, &Entry) -> T) -> Vec<T> {
        let entries = self.lock();
        let mut pending: Vec<_> = entries
            .iter()
            .filter(|(_, entry)| entry.task == task && !entry.given)
            .collect();
        pending.sort_by_key(|(_, entry)| entry.place);
        pending
            .into_iter()
            .map(|(id, entry)| take(id, entry))
            .collect()
    }

    /// Claims `ids` in memory and returns what settling them writes: a
    /// tombstone without the text, or nothing once Ensemblr confirmed.
    fn claim(&self, ids: &[String]) -> Changes {
        let mut entries = self.lock();
        ids.iter()
            .filter_map(|id| {
                let entry = entries.get_mut(id)?;
                entry.taken = true;
                let tombstone = (!entry.acked).then(|| Entry {
                    text: String::new(),
                    given: true,
                    ..*entry
                });
                Some((id.clone(), tombstone))
            })
            .collect()
    }

    /// Persists `changes` and `events` together, then installs the changes
    /// while preserving concurrent memory claims. Nothing to write is no write.
    async fn save(
        &self,
        changes: Changes,
        events: Vec<Event>,
    ) -> Result<Vec<Recorded>, StoreFailure> {
        if changes.is_empty() && events.is_empty() {
            return Ok(Vec::new());
        }
        let meta = changes
            .iter()
            .map(|(id, entry)| {
                let value = entry
                    .as_ref()
                    .map(serde_json::to_string)
                    .transpose()
                    .map_err(|error| StoreError::Unwritable {
                        reason: error.to_string(),
                    })?
                    .unwrap_or_default();
                Ok((format!("{PREFIX}{id}"), value))
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        let recorded = self.store.append_with_meta(events, meta).await?;
        let mut current = self.lock();
        for (id, entry) in changes {
            match entry {
                Some(entry) => {
                    let taken = current.get(&id).is_some_and(|entry| entry.taken);
                    current.insert(id, Entry { taken, ..entry });
                }
                None => {
                    current.remove(&id);
                }
            }
        }
        Ok(recorded)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::Arc;

    use super::Messages;
    use crate::registry::{Registry, Shared};
    use crate::store::StoreHandle;
    use concierge_core::TaskId;
    use concierge_event::TaskEvent;
    use concierge_protocol::{FailureKind, NewTask};

    /// A registry over an empty history of its own, with the folder that holds it.
    pub(in crate::ensemblr) fn fixture() -> (tempfile::TempDir, Arc<Registry>) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().to_owned();
        let (store, _) = StoreHandle::open(&path.join("history.db")).unwrap();
        let shared = Shared::for_tests(
            store,
            crate::layout::Layout::new(path.clone(), path.clone()),
            path,
            "fixture",
            0,
        );
        (directory, Arc::new(Registry::new(shared)))
    }

    /// Creates a Task in `registry` and returns its id.
    pub(in crate::ensemblr) async fn create(registry: &Registry) -> TaskId {
        registry.create(NewTask::default()).await.unwrap().id
    }

    #[tokio::test]
    async fn a_crash_before_acknowledgement_restores_the_taken_message() {
        let (_directory, registry) = fixture();
        let task = create(&registry).await;
        let store = &registry.shared.store;
        let messages = Messages::load(store);
        messages
            .accept("message-1", task, "hello".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            messages.next(task),
            Some(("message-1".into(), "hello".into()))
        );
        drop(messages);
        let restored = Messages::load(store);
        assert_eq!(restored.unacked(), vec!["message-1"]);
        assert_eq!(
            restored.next(task),
            Some(("message-1".into(), "hello".into()))
        );
        restored
            .accept("message-1", task, "repeat".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(restored.waiting(task), vec!["hello"]);
    }

    #[tokio::test]
    async fn acknowledged_held_messages_survive_and_settled_messages_do_not_repeat() {
        let (_directory, registry) = fixture();
        let task = create(&registry).await;
        let store = &registry.shared.store;
        let messages = Messages::load(store);
        messages
            .accept("first", task, "one".into())
            .await
            .unwrap()
            .unwrap();
        messages.confirmed(&["first".into()]).await.unwrap();
        let restored = Messages::load(store);
        assert_eq!(restored.unacked(), Vec::<String>::new());
        assert_eq!(restored.next(task), Some(("first".into(), "one".into())));
        restored
            .settle(&["first".into()], Vec::new())
            .await
            .unwrap();
        assert!(!Messages::load(store).contains("first"));
        restored
            .accept("second", task, "two".into())
            .await
            .unwrap()
            .unwrap();
        restored
            .settle(&["second".into()], Vec::new())
            .await
            .unwrap();
        let restored = Messages::load(store);
        assert_eq!(restored.next(task), None);
        assert_eq!(restored.unacked(), vec!["second"]);
        restored
            .accept("second", task, "repeat".into())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(restored.waiting(task), Vec::<String>::new());
        restored.confirmed(&["second".into()]).await.unwrap();
        assert!(!Messages::load(store).contains("second"));
    }
    #[tokio::test]
    async fn message_ids_are_bounded_and_invalid_ids_leave_no_durable_entry() {
        let (_directory, registry) = fixture();
        let task = create(&registry).await;
        let messages = Messages::load(&registry.shared.store);
        for id in [
            String::new(),
            "a".repeat(65),
            "bad_id".to_owned(),
            "é".to_owned(),
        ] {
            assert!(messages.accept(&id, task, "text".into()).await.is_err());
            assert!(!messages.contains(&id));
        }
        messages
            .accept(&"a".repeat(64), task, "text".into())
            .await
            .unwrap()
            .unwrap();
        assert!(messages.contains(&"a".repeat(64)));
    }
    #[tokio::test]
    async fn a_failed_settlement_never_releases_the_message_before_restart() {
        use concierge_core::{Folder, FolderMode};
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let (_directory, registry) = fixture();
        let task = create(&registry).await;
        let store = &registry.shared.store;
        let messages = Messages::load(store);
        messages
            .accept("first", task, "one".into())
            .await
            .unwrap()
            .unwrap();
        let event = TaskEvent::FolderAttached {
            task,
            folder: Folder::new(OsStr::from_bytes(b"/invalid/\xff")).unwrap(),
            mode: FolderMode::ReadAndWrite,
        }
        .into();
        assert!(
            messages
                .settle(&["first".into()], vec![event])
                .await
                .is_err()
        );
        assert_eq!(messages.next(task), None);
        assert!(!messages.has_waiting(task));
        assert_eq!(
            Messages::load(store).next(task),
            Some(("first".into(), "one".into()))
        );
    }

    #[tokio::test]
    async fn a_deletion_and_an_arriving_message_leave_no_message_without_its_task() {
        for deletion_first in [true, false] {
            let (_directory, registry) = fixture();
            let task = create(&registry).await;
            let store = &registry.shared.store;
            let messages = Messages::load(store);
            let gate = messages.writes.lock().await;
            let delete = messages.settle_task(task, |_| vec![TaskEvent::Deleted { task }.into()]);
            let accept = messages.accept("m-1", task, "hello".into());
            let open = async { drop(gate) };
            let (deleted, accepted) = if deletion_first {
                let (deleted, accepted, ()) = tokio::join!(delete, accept, open);
                (deleted, accepted)
            } else {
                let (accepted, deleted, ()) = tokio::join!(accept, delete, open);
                (deleted, accepted)
            };
            deleted.unwrap();
            assert_eq!(accepted.unwrap().is_err(), deletion_first);
            assert_eq!(Messages::load(store).tasks(), Vec::new());
        }
    }

    #[tokio::test]
    async fn a_deletion_elsewhere_leaves_no_message_that_arrived_around_it() {
        for message_first in [true, false] {
            let (_directory, registry) = fixture();
            let task = create(&registry).await;
            let store = &registry.shared.store;
            let messages = &registry.shared.ensemblr.messages;
            let handle = registry.task(task).await.unwrap();
            let accepting = message_first.then_some(messages.writes.lock().await);
            let deleted = store
                .append_with_meta(vec![TaskEvent::Deleted { task }.into()], Vec::new())
                .await
                .unwrap();
            let mut settling = messages.settling.subscribe();
            handle.remote(deleted, false);
            if message_first {
                settling.changed().await.unwrap();
                let entry = super::Entry {
                    task,
                    text: "hello".into(),
                    place: 1,
                    acked: false,
                    given: false,
                    taken: false,
                };
                messages
                    .save(vec![("m-1".into(), Some(entry))], Vec::new())
                    .await
                    .unwrap();
            }
            drop(accepting);
            if !message_first {
                let accepted = messages.accept("m-1", task, "hello".into()).await;
                assert!(accepted.unwrap().is_err());
            }
            handle.stop().await;
            assert_eq!(Messages::load(store).tasks(), Vec::new());
        }
    }

    #[tokio::test]
    async fn a_message_for_an_archived_task_is_refused_and_not_saved() {
        let (_directory, registry) = fixture();
        let task = create(&registry).await;
        let store = &registry.shared.store;
        store
            .append_with_meta(vec![TaskEvent::Archived { task }.into()], Vec::new())
            .await
            .unwrap();
        let messages = Messages::load(store);
        let refused = messages.accept("m-1", task, "hello".into()).await.unwrap();
        assert_eq!(refused.unwrap_err().kind, FailureKind::Archived);
        assert!(!messages.contains("m-1"));
    }

    #[tokio::test]
    async fn an_unreadable_message_is_set_aside_and_the_rest_still_work() {
        let (_directory, registry) = fixture();
        let task = create(&registry).await;
        let store = &registry.shared.store;
        Messages::load(store)
            .accept("good", task, "one".into())
            .await
            .unwrap()
            .unwrap();
        let bad = ("ensemblr_message:bad".to_owned(), "{".to_owned());
        store
            .append_with_meta(Vec::new(), vec![bad.clone()])
            .await
            .unwrap();
        let messages = Messages::load(store);
        assert_eq!(messages.waiting(task), vec!["one"]);
        let again = messages.accept("bad", task, "two".into()).await.unwrap();
        assert!(again.is_err());
        assert_eq!(store.meta_now(&bad.0).unwrap(), Some(bad.1));
        messages
            .settle_task(task, |_| vec![TaskEvent::Deleted { task }.into()])
            .await
            .unwrap();
        assert_eq!(Messages::load(store).tasks(), Vec::new());
    }

    #[tokio::test]
    async fn a_failed_read_suspends_acceptance_but_not_deletion() {
        let (directory, registry) = fixture();
        let task = create(&registry).await;
        let store = &registry.shared.store;
        rusqlite::Connection::open(directory.path().join("history.db"))
            .unwrap()
            .execute(
                "INSERT INTO meta (key, value) VALUES ('ensemblr_message:x', CAST(X'ff' AS TEXT))",
                [],
            )
            .unwrap();
        let messages = Messages::load(store);
        assert!(messages.accept("new", task, "one".into()).await.is_err());
        messages
            .settle_task(task, |_| vec![TaskEvent::Deleted { task }.into()])
            .await
            .unwrap();
        assert!(
            store
                .read_now(|reader| reader.task(task))
                .unwrap()
                .is_none()
        );
    }
}
