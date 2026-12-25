//! The history store, shared by every Task's actor.
//!
//! [`Store`] is synchronous and has one writer, so it lives on a thread of
//! its own and takes appends through a channel, in the order they arrive.
//! Reads go through a [`Reader`] on the blocking pool, so a long search
//! never holds up an append.

#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use concierge_core::{AccountChoice, AccountId, MachineId, TaskId};
use concierge_event::{Event, Recorded, Replicated};
use concierge_store::{
    CatalogEntry, CatalogKey, Ingested, KnownHash, Reader, SealedKey, SharedEvent, Store,
    StoreError, Thing,
};
use tokio::sync::{mpsc, oneshot, watch};

use crate::automation;
use crate::task::cut_off;

type Appended = Result<Vec<Recorded>, StoreError>;

/// What the store's thread is asked to do.
enum Message {
    /// Append `events` and set each `meta` pair, all in one transaction,
    /// with what they create in `account` when it is given (ADR 0097).
    Append {
        account: Option<AccountChoice>,
        events: Vec<Event>,
        meta: Vec<(String, String)>,
        answer: oneshot::Sender<Appended>,
    },
    /// Write `save` down in the catalog of Connectors and forget `remove`.
    Catalog {
        save: Vec<CatalogEntry>,
        remove: Vec<CatalogKey>,
        answer: oneshot::Sender<Result<(), StoreError>>,
    },
    /// Read the value of a meta key.
    Meta {
        key: String,
        answer: oneshot::Sender<Result<Option<String>, StoreError>>,
    },
    /// Remember what this Machine read of each file in `hashes` (ADR 0074).
    RememberHashes {
        hashes: Vec<KnownHash>,
        answer: oneshot::Sender<Result<(), StoreError>>,
    },
    /// Forget the hashes of a directory and everything under it.
    ForgetHashes {
        directory: PathBuf,
        answer: oneshot::Sender<Result<(), StoreError>>,
    },
    /// Run some work of the store's own, such as taking in events another
    /// Machine wrote. The work answers for itself.
    With(Box<dyn FnOnce(&mut Store) + Send>),
}

/// A handle on the store's thread and its reader. Cheap to clone.
#[derive(Debug, Clone)]
pub(crate) struct StoreHandle {
    appends: mpsc::UnboundedSender<Message>,
    reader: Arc<Mutex<Reader>>,
    /// A reader of its own for [`StoreHandle::read_now`], so a read on the
    /// calling thread never waits behind a long one on the blocking pool.
    quick: Arc<Mutex<Reader>>,
    machine: MachineId,
    /// Counts the appends of events this Machine wrote, for the sync
    /// engines to send them up (ADR 0073). Meta alone doesn't count.
    written: Arc<watch::Sender<u64>>,
}

/// Why the store can't be reached.
#[derive(Debug, thiserror::Error)]
pub(crate) enum StoreFailure {
    /// The store refused or failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The store's thread has stopped.
    #[error("the history store has stopped")]
    Stopped,
}

impl StoreHandle {
    /// Opens the database at `path` and starts its writer for a fixture.
    #[cfg(test)]
    pub(crate) fn open(path: &Path) -> Result<(Self, thread::JoinHandle<()>), StoreError> {
        Self::from_store(Store::open(path)?, None)
    }

    /// Starts the writer for an open `store` and returns its handle and
    /// thread. The thread ends when the last handle is dropped. It keeps
    /// `data_lock` even if shutdown stops waiting for it, until the store closes.
    ///
    /// Before it starts, the Runs a crashed or stopped daemon left without
    /// an outcome are marked interrupted, and the turns a crashed one left
    /// unfinished are recorded as cut off: no Task runs yet, so none of
    /// them can still be going.
    ///
    /// # Errors
    ///
    /// Returns the store recovery, reader or thread setup error.
    pub(crate) fn from_store(
        store: Store,
        data_lock: Option<ensemblr_socket::local::DataLock>,
    ) -> Result<(Self, thread::JoinHandle<()>), StoreError> {
        let mut owned = LockedStore { store, data_lock };
        automation::recover_runs(&mut owned.store)?;
        cut_off::recover_turns(&mut owned.store)?;
        let machine = owned.store.machine();
        let reader = owned.store.reader()?;
        let quick = owned.store.reader()?;
        let (appends, received) = mpsc::unbounded_channel();
        let written = Arc::new(watch::channel(0).0);
        let writer = thread::Builder::new()
            .name("concierge-store".to_owned())
            .spawn({
                let written = Arc::clone(&written);
                move || {
                    owned.run(received, &written);
                }
            })
            .map_err(|error| StoreError::Unwritable {
                reason: format!("couldn't start the store's thread: {error}"),
            })?;
        let handle = Self {
            appends,
            reader: Arc::new(Mutex::new(reader)),
            quick: Arc::new(Mutex::new(quick)),
            machine,
            written,
        };
        Ok((handle, writer))
    }

    /// The stream of This Machine only, which no server gets (ADR 0097).
    pub(crate) const fn machine(&self) -> MachineId {
        self.machine
    }

    /// Tells the sync engines that this Machine wrote events outside an
    /// append, as a move to another Account does (ADR 0097).
    pub(crate) fn tell_engines(&self) {
        self.written
            .send_modify(|count| *count = count.wrapping_add(1));
    }

    /// What tells a sync engine that this Machine wrote events: it changes
    /// after every append of them (ADR 0073). Each engine holds its own.
    pub(crate) fn watch_written(&self) -> watch::Receiver<u64> {
        self.written.subscribe()
    }

    /// Runs `work` on the store's thread, in order with the appends before
    /// it, and answers with what it returns.
    pub(crate) async fn with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Store) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreFailure> {
        let (answer, answered) = oneshot::channel();
        self.appends
            .send(Message::With(Box::new(move |store| {
                // The caller may have gone; the work is done either way.
                let _gone = answer.send(work(store));
            })))
            .map_err(|_| StoreFailure::Stopped)?;
        Ok(answered.await.map_err(|_| StoreFailure::Stopped)??)
    }

    /// Takes in `events` that other Machines wrote, which came down from
    /// `account`'s server (ADR 0073, 0097). What they changed is what the
    /// answer says.
    pub(crate) async fn ingest_via(
        &self,
        account: AccountId,
        events: Vec<Replicated>,
    ) -> Result<Ingested, StoreFailure> {
        self.with(move |store| {
            let ingested = store.ingest_via(account, events);
            if let Err(error) = &ingested {
                tracing::error!(%error, "couldn't take in events from another Machine");
            }
            ingested
        })
        .await
    }

    /// Takes in `events` that other Accounts' Machines wrote in Tasks they
    /// share with `account`, as [`StoreHandle::ingest_via`] does.
    pub(crate) async fn ingest_shared_via(
        &self,
        account: AccountId,
        events: Vec<SharedEvent>,
    ) -> Result<Ingested, StoreFailure> {
        self.with(move |store| {
            let ingested = store.ingest_shared_via(account, events);
            if let Err(error) = &ingested {
                tracing::error!(%error, "couldn't take in events from another Account");
            }
            ingested
        })
        .await
    }

    /// The live stream of `choice`, read at once; see
    /// [`StoreHandle::read_now`].
    pub(crate) fn stream_for(&self, choice: AccountChoice) -> Option<MachineId> {
        self.read_now(move |reader| reader.stream_for(choice))
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't read this Machine's streams");
                None
            })
    }

    /// Where `thing` lives, read at once: This Machine only for a thing the
    /// log holds no start of, or that can't be read, which is logged.
    pub(crate) fn home_now(&self, thing: &Thing) -> AccountChoice {
        let thing = thing.clone();
        self.read_now(move |reader| reader.home(&thing))
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't read where a thing lives");
                None
            })
            .unwrap_or(AccountChoice::ThisMachineOnly)
    }

    /// Whether `automation` runs on this Machine: whether its Run machines
    /// name the stream of its Account (ADR 0092, 0097).
    pub(crate) fn runs_here(&self, automation: &concierge_core::Automation) -> bool {
        automation.runs_on(self.stream_of(&Thing::Automation(automation.id())))
    }

    /// The stream `thing`'s events go into, read at once: its Account's, or
    /// This Machine only's. A Machine id that names this Machine to the
    /// other Machines `thing` reaches, such as in its Folder mappings and
    /// its leases.
    pub(crate) fn stream_of(&self, thing: &Thing) -> MachineId {
        self.stream_for(self.home_now(thing))
            .unwrap_or(self.machine)
    }

    /// Appends `events`, in order, all or none.
    pub(crate) async fn append(&self, events: Vec<Event>) -> Result<Vec<Recorded>, StoreFailure> {
        self.append_with_meta(events, Vec::new()).await
    }

    /// Appends `event`, an invitation or a removal, with the Task keys it
    /// carries sealed to other Accounts, in one transaction (ADR 0098).
    pub(crate) async fn append_sealed(
        &self,
        event: Event,
        sealed: Vec<SealedKey>,
    ) -> Result<Vec<Recorded>, StoreFailure> {
        let recorded = self
            .with(move |store| store.append_sealed(event, &sealed))
            .await?;
        self.tell_engines();
        Ok(vec![recorded])
    }

    /// Appends `events` and sets each `(key, value)` of `meta`, all or none.
    /// Meta is machine-local state that has to stay in step with the log,
    /// such as the schedule slot an Automation last fired.
    pub(crate) async fn append_with_meta(
        &self,
        events: Vec<Event>,
        meta: Vec<(String, String)>,
    ) -> Result<Vec<Recorded>, StoreFailure> {
        self.append_to(None, events, meta).await
    }

    /// [`StoreHandle::append_with_meta`], with what the events create
    /// living in `account` (ADR 0097; see [`Store::append_in`]).
    pub(crate) async fn append_in(
        &self,
        account: AccountChoice,
        events: Vec<Event>,
        meta: Vec<(String, String)>,
    ) -> Result<Vec<Recorded>, StoreFailure> {
        self.append_to(Some(account), events, meta).await
    }

    async fn append_to(
        &self,
        account: Option<AccountChoice>,
        events: Vec<Event>,
        meta: Vec<(String, String)>,
    ) -> Result<Vec<Recorded>, StoreFailure> {
        if events.is_empty() && meta.is_empty() {
            return Ok(Vec::new());
        }
        let (answer, appended) = oneshot::channel();
        self.appends
            .send(Message::Append {
                account,
                events,
                meta,
                answer,
            })
            .map_err(|_| StoreFailure::Stopped)?;
        Ok(appended.await.map_err(|_| StoreFailure::Stopped)??)
    }

    /// Writes each of `save` down in the catalog of Connectors and forgets
    /// each of `remove`, all or none, in order with the appends before it.
    pub(crate) async fn update_catalog(
        &self,
        save: Vec<CatalogEntry>,
        remove: Vec<CatalogKey>,
    ) -> Result<(), StoreFailure> {
        if save.is_empty() && remove.is_empty() {
            return Ok(());
        }
        let (answer, updated) = oneshot::channel();
        self.appends
            .send(Message::Catalog {
                save,
                remove,
                answer,
            })
            .map_err(|_| StoreFailure::Stopped)?;
        Ok(updated.await.map_err(|_| StoreFailure::Stopped)??)
    }

    /// The value last set for the meta key `key`, in order with the
    /// appends before it.
    pub(crate) async fn meta(&self, key: &str) -> Result<Option<String>, StoreFailure> {
        let (answer, value) = oneshot::channel();
        self.appends
            .send(Message::Meta {
                key: key.to_owned(),
                answer,
            })
            .map_err(|_| StoreFailure::Stopped)?;
        Ok(value.await.map_err(|_| StoreFailure::Stopped)??)
    }

    /// The value last set for the meta key `key`, read at once on the
    /// calling thread. For the daemon's start, before anything is running
    /// to wait on; [`StoreHandle::meta`] is the one to use otherwise.
    pub(crate) fn meta_now(&self, key: &str) -> Result<Option<String>, StoreFailure> {
        let reader = self.reader.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(reader.meta(key)?)
    }

    /// Remembers what this Machine read of each file in `hashes`, so a file
    /// whose size and modification time still match isn't read again
    /// (ADR 0074). Machine-local: it never replicates.
    pub(crate) async fn remember_hashes(&self, hashes: Vec<KnownHash>) -> Result<(), StoreFailure> {
        if hashes.is_empty() {
            return Ok(());
        }
        let (answer, remembered) = oneshot::channel();
        self.appends
            .send(Message::RememberHashes { hashes, answer })
            .map_err(|_| StoreFailure::Stopped)?;
        Ok(remembered.await.map_err(|_| StoreFailure::Stopped)??)
    }

    /// Forgets the hashes remembered of `directory` and of everything under
    /// it, such as a Scratch whose Task was removed.
    pub(crate) async fn forget_hashes_under(&self, directory: PathBuf) -> Result<(), StoreFailure> {
        let (answer, forgotten) = oneshot::channel();
        self.appends
            .send(Message::ForgetHashes { directory, answer })
            .map_err(|_| StoreFailure::Stopped)?;
        Ok(forgotten.await.map_err(|_| StoreFailure::Stopped)??)
    }

    /// Removes `task` from `account` for good (ADR 0079, 0095, 0097): the
    /// events of it the Account's Machines wrote become tombstones, in order
    /// with the appends before it. Returns whether the Task is still here,
    /// because it moved to another Account first.
    pub(crate) async fn remove_task_from(
        &self,
        task: TaskId,
        account: AccountId,
    ) -> Result<bool, StoreFailure> {
        self.with(move |store| {
            let removed = store.remove_task_from(task, account);
            if let Err(error) = &removed {
                tracing::error!(%error, %task, "couldn't remove a Task from the history store");
            }
            removed
        })
        .await
    }

    /// Drops every event of `account`, which this Machine signed out of
    /// (ADR 0097), and returns the Tasks gone from the log with it.
    pub(crate) async fn forget_account(
        &self,
        account: AccountId,
    ) -> Result<Vec<TaskId>, StoreFailure> {
        self.with(move |store| store.forget_account(account)).await
    }

    /// Runs `read` at once on the calling thread, on a reader no async read
    /// waits for. For what has to be known where nothing can wait, such as
    /// the actor of a Task publishing a change; keep it to a few small
    /// queries. [`StoreHandle::read`] is the one to use otherwise.
    pub(crate) fn read_now<T>(
        &self,
        read: impl FnOnce(&Reader) -> Result<T, StoreError>,
    ) -> Result<T, StoreFailure> {
        let reader = self.quick.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(read(&reader)?)
    }

    /// Runs `read` on the reader, off the async threads.
    pub(crate) async fn read<T, F>(&self, read: F) -> Result<T, StoreFailure>
    where
        T: Send + 'static,
        F: FnOnce(&Reader) -> Result<T, StoreError> + Send + 'static,
    {
        let reader = Arc::clone(&self.reader);
        tokio::task::spawn_blocking(move || {
            let reader = reader.lock().unwrap_or_else(PoisonError::into_inner);
            read(&reader)
        })
        .await
        .map_err(|_| StoreFailure::Stopped)?
        .map_err(StoreFailure::Store)
    }
}

fn write(
    mut store: Store,
    mut messages: mpsc::UnboundedReceiver<Message>,
    written: &watch::Sender<u64>,
) {
    while let Some(message) = messages.blocking_recv() {
        match message {
            Message::Append {
                account,
                events,
                meta,
                answer,
            } => {
                let pairs: Vec<(&str, &str)> = meta
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str()))
                    .collect();
                let wrote_events = !events.is_empty();
                let appended = match account {
                    Some(account) => store.append_in(account, events, &pairs),
                    None => store.append_with_meta(events, &pairs),
                };
                if let Err(error) = &appended {
                    tracing::error!(%error, "couldn't write to the history store");
                } else if wrote_events {
                    written.send_modify(|count| *count = count.wrapping_add(1));
                }
                // The caller may have gone; the events are written either way.
                let _gone = answer.send(appended);
            }
            Message::Catalog {
                save,
                remove,
                answer,
            } => {
                let updated = store.update_catalog(&save, &remove);
                if let Err(error) = &updated {
                    tracing::error!(%error, "couldn't write the catalog of Connectors");
                }
                // The caller may have gone.
                let _gone = answer.send(updated);
            }
            Message::Meta { key, answer } => {
                // The caller may have gone.
                let _gone = answer.send(store.meta(&key));
            }
            Message::RememberHashes { hashes, answer } => {
                // The caller may have gone.
                let _gone = answer.send(store.remember_hashes(&hashes));
            }
            Message::ForgetHashes { directory, answer } => {
                // The caller may have gone.
                let _gone = answer.send(store.forget_hashes_under(&directory));
            }
            Message::With(work) => work(&mut store),
        }
    }
}

/// Keeps the store ahead of its exclusive claim on every error path.
struct LockedStore {
    store: Store,
    data_lock: Option<ensemblr_socket::local::DataLock>,
}

impl LockedStore {
    /// Writes `messages` to the owned store, publishing `written`, and releases its claim after closure.
    fn run(self, messages: mpsc::UnboundedReceiver<Message>, written: &watch::Sender<u64>) {
        write(self.store, messages, written);
        drop(self.data_lock);
    }
}
