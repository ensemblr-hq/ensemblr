//! The history store, shared by every Task's actor.
//!
//! [`Store`] is synchronous and has one writer, so it lives on a thread of
//! its own and takes appends through a channel, in the order they arrive.
//! Reads go through a [`Reader`] on the blocking pool, so a long search
//! never holds up an append.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use concierge_store::{Event, Reader, Recorded, Store, StoreError};
use tokio::sync::{mpsc, oneshot};

type Appended = Result<Vec<Recorded>, StoreError>;

/// A handle on the store's thread and its reader. Cheap to clone.
#[derive(Debug, Clone)]
pub(crate) struct StoreHandle {
    appends: mpsc::UnboundedSender<(Vec<Event>, oneshot::Sender<Appended>)>,
    reader: Arc<Mutex<Reader>>,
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
    pub(crate) fn open(path: &Path) -> Result<(Self, thread::JoinHandle<()>), StoreError> {
        let store = Store::open(path)?;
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
        };
        Ok((handle, writer))
    }

    /// Appends `events`, in order, all or none.
    pub(crate) async fn append(&self, events: Vec<Event>) -> Result<Vec<Recorded>, StoreFailure> {
        if events.is_empty() {
            return Ok(Vec::new());
        }
        let (answer, appended) = oneshot::channel();
        self.appends
            .send((events, answer))
            .map_err(|_| StoreFailure::Stopped)?;
        Ok(appended.await.map_err(|_| StoreFailure::Stopped)??)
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
    mut appends: mpsc::UnboundedReceiver<(Vec<Event>, oneshot::Sender<Appended>)>,
) {
    while let Some((events, answer)) = appends.blocking_recv() {
        let appended = store.append_all(events);
        if let Err(error) = &appended {
            tracing::error!(%error, "couldn't write to the history store");
        }
        // The caller may have gone; the events are written either way.
        let _gone = answer.send(appended);
    }
}
