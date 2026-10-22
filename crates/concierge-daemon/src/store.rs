//! The history store, shared by every Task's actor.
//!
//! [`Store`] is synchronous and has one writer, so it lives on a thread of
//! its own and takes appends through a channel, in the order they arrive.
//! Reads go through a [`Reader`] on the blocking pool, so a long search
//! never holds up an append.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use concierge_core::{MachineId, TaskId};
use concierge_event::{Event, Recorded, Replicated};
use concierge_store::{
    CatalogEntry, CatalogKey, Ingested, KnownHash, Reader, SharedEvent, Store, StoreError,
};
use tokio::sync::{Notify, mpsc, oneshot};

use crate::automation;
use crate::task::cut_off;

type Appended = Result<Vec<Recorded>, StoreError>;

/// What the store's thread is asked to do.
enum Message {
    /// Append `events` and set each `meta` pair, all in one transaction.
    Append {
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
    /// Take in events other Machines wrote (ADR 0073).
    Ingest {
        events: Vec<Replicated>,
        answer: oneshot::Sender<Result<Ingested, StoreError>>,
    },
    /// Take in events other Accounts' Machines wrote in Tasks they share
    /// with this one (ADR 0066).
    IngestShared {
        events: Vec<SharedEvent>,
        answer: oneshot::Sender<Result<Ingested, StoreError>>,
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
    /// Remove a Task for good: its events become tombstones.
    RemoveTask {
        task: TaskId,
        answer: oneshot::Sender<Result<(), StoreError>>,
    },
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
    /// Woken after every append of events this Machine wrote, for the sync
    /// engine to send them up (ADR 0073). Meta alone doesn't wake it.
    written: Arc<Notify>,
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
    /// Opens the database at `path` and starts the thread that writes to
    /// it. The thread ends when the last handle is dropped.
    ///
    /// Before it starts, the Runs a crashed or stopped daemon left without
    /// an outcome are marked interrupted, and the turns a crashed one left
    /// unfinished are recorded as cut off: no Task runs yet, so none of
    /// them can still be going.
    pub(crate) fn open(path: &Path) -> Result<(Self, thread::JoinHandle<()>), StoreError> {
        let mut store = Store::open(path)?;
        automation::recover_runs(&mut store)?;
        cut_off::recover_turns(&mut store)?;
        let machine = store.machine();
        let reader = store.reader()?;
        let quick = store.reader()?;
        let (appends, received) = mpsc::unbounded_channel();
        let written = Arc::new(Notify::new());
        let writer = thread::Builder::new()
            .name("concierge-store".to_owned())
            .spawn({
                let written = Arc::clone(&written);
                move || write(store, received, &written)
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

    /// This Machine's id.
    pub(crate) const fn machine(&self) -> MachineId {
        self.machine
    }

    /// Completes once this Machine has written events since it was last
    /// asked, or at once if it has. The sync engine waits on it (ADR 0073).
    pub(crate) async fn written(&self) {
        self.written.notified().await;
    }

    /// Takes in `events` that other Machines wrote, in order with the
    /// appends before it. What they changed is what the answer says.
    pub(crate) async fn ingest(&self, events: Vec<Replicated>) -> Result<Ingested, StoreFailure> {
        self.ask(|answer| Message::Ingest { events, answer }).await
    }

    /// Takes in `events` that other Accounts' Machines wrote in Tasks they
    /// share with this one, as [`StoreHandle::ingest`] does.
    pub(crate) async fn ingest_shared(
        &self,
        events: Vec<SharedEvent>,
    ) -> Result<Ingested, StoreFailure> {
        self.ask(|answer| Message::IngestShared { events, answer })
            .await
    }

    /// Sends the store's thread the message `message` makes around where
    /// it answers, and waits for the answer.
    async fn ask<T>(
        &self,
        message: impl FnOnce(oneshot::Sender<Result<T, StoreError>>) -> Message,
    ) -> Result<T, StoreFailure> {
        let (answer, answered) = oneshot::channel();
        self.appends
            .send(message(answer))
            .map_err(|_| StoreFailure::Stopped)?;
        Ok(answered.await.map_err(|_| StoreFailure::Stopped)??)
    }

    /// Appends `events`, in order, all or none.
    pub(crate) async fn append(&self, events: Vec<Event>) -> Result<Vec<Recorded>, StoreFailure> {
        self.append_with_meta(events, Vec::new()).await
    }

    /// Appends `events` and sets each `(key, value)` of `meta`, all or none.
    /// Meta is machine-local state that has to stay in step with the log,
    /// such as the schedule slot an Automation last fired.
    pub(crate) async fn append_with_meta(
        &self,
        events: Vec<Event>,
        meta: Vec<(String, String)>,
    ) -> Result<Vec<Recorded>, StoreFailure> {
        if events.is_empty() && meta.is_empty() {
            return Ok(Vec::new());
        }
        let (answer, appended) = oneshot::channel();
        self.appends
            .send(Message::Append {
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

    /// Removes `task` for good (ADR 0079, 0095): each of its events becomes
    /// the Task's tombstone and its rows leave the projections, in order
    /// with the appends before it.
    pub(crate) async fn remove_task(&self, task: TaskId) -> Result<(), StoreFailure> {
        self.ask(|answer| Message::RemoveTask { task, answer })
            .await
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

fn write(mut store: Store, mut messages: mpsc::UnboundedReceiver<Message>, written: &Notify) {
    while let Some(message) = messages.blocking_recv() {
        match message {
            Message::Append {
                events,
                meta,
                answer,
            } => {
                let pairs: Vec<(&str, &str)> = meta
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str()))
                    .collect();
                let wrote_events = !events.is_empty();
                let appended = store.append_with_meta(events, &pairs);
                if let Err(error) = &appended {
                    tracing::error!(%error, "couldn't write to the history store");
                } else if wrote_events {
                    written.notify_one();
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
            Message::RemoveTask { task, answer } => {
                let removed = store.remove_task(task);
                if let Err(error) = &removed {
                    tracing::error!(%error, %task, "couldn't remove a Task from the history store");
                }
                // The caller may have gone; the Task is removed either way.
                let _gone = answer.send(removed);
            }
            Message::Ingest { events, answer } => {
                let ingested = store.ingest(events);
                if let Err(error) = &ingested {
                    tracing::error!(%error, "couldn't take in events from another Machine");
                }
                // The caller may have gone; the events are in either way.
                let _gone = answer.send(ingested);
            }
            Message::IngestShared { events, answer } => {
                let ingested = store.ingest_shared(events);
                if let Err(error) = &ingested {
                    tracing::error!(%error, "couldn't take in events from another Account");
                }
                // The caller may have gone; the events are in either way.
                let _gone = answer.send(ingested);
            }
        }
    }
}
