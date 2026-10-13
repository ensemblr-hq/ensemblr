//! The history store, shared by every Task's actor.
//!
//! [`Store`] is synchronous and has one writer, so it lives on a thread of
//! its own and takes appends through a channel, in the order they arrive.
//! Reads go through a [`Reader`] on the blocking pool, so a long search
//! never holds up an append.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use concierge_core::MachineId;
use concierge_event::{Event, Recorded};
use concierge_store::{CatalogEntry, CatalogKey, Reader, Store, StoreError};
use tokio::sync::{mpsc, oneshot};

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
}

/// A handle on the store's thread and its reader. Cheap to clone.
#[derive(Debug, Clone)]
pub(crate) struct StoreHandle {
    appends: mpsc::UnboundedSender<Message>,
    reader: Arc<Mutex<Reader>>,
    machine: MachineId,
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
        let (appends, received) = mpsc::unbounded_channel();
        let writer = thread::Builder::new()
            .name("concierge-store".to_owned())
            .spawn(move || write(store, received))
            .map_err(|error| StoreError::Unwritable {
                reason: format!("couldn't start the store's thread: {error}"),
            })?;
        let handle = Self {
            appends,
            reader: Arc::new(Mutex::new(reader)),
            machine,
        };
        Ok((handle, writer))
    }

    /// This Machine's id.
    pub(crate) const fn machine(&self) -> MachineId {
        self.machine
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

fn write(mut store: Store, mut messages: mpsc::UnboundedReceiver<Message>) {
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
                let appended = store.append_with_meta(events, &pairs);
                if let Err(error) = &appended {
                    tracing::error!(%error, "couldn't write to the history store");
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
        }
    }
}
