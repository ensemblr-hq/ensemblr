//! What one session holds for the calls it hasn't finished with: a place for
//! each, taken before anything of the call is opened, and room for the input
//! kept until it is answered. The sandboxed agent can post as many calls as
//! it likes, and each costs this process open files and memory.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::dir::MAX_REQUEST;

/// The most calls held at once, asked about or being answered. Each keeps
/// its directory open, and a daemon of launchd has 256 files to itself.
pub(super) const MAX_OPEN_CALLS: usize = 32;
/// The most bytes of hook input kept for calls not answered yet: two of the
/// biggest the gate reads.
const MAX_HELD_BYTES: u64 = 2 * MAX_REQUEST;

/// The places of one session.
#[derive(Debug)]
pub(super) struct Places {
    open: Arc<Semaphore>,
    bytes: Arc<Semaphore>,
    names: Arc<Mutex<HashSet<String>>>,
}

/// One call's place, given up when dropped.
#[derive(Debug)]
pub(super) struct Place {
    name: String,
    names: Arc<Mutex<HashSet<String>>>,
    bytes: Arc<Semaphore>,
    _open: OwnedSemaphorePermit,
    room: Option<OwnedSemaphorePermit>,
}

impl Places {
    /// [`MAX_OPEN_CALLS`] places, all free, with [`MAX_HELD_BYTES`] of room.
    pub(super) fn new() -> Self {
        let room = usize::try_from(MAX_HELD_BYTES).unwrap_or(Semaphore::MAX_PERMITS);
        Self {
            open: Arc::new(Semaphore::new(MAX_OPEN_CALLS)),
            bytes: Arc::new(Semaphore::new(room)),
            names: Arc::default(),
        }
    }

    /// Takes a place for the call directory `name`, waiting while none is
    /// free. Returns `None` for a call that already has one, since one answer
    /// is all a call gets.
    pub(super) async fn take(&self, name: &str) -> Option<Place> {
        if locked(&self.names).contains(name) {
            return None;
        }
        let open = Arc::clone(&self.open).acquire_owned().await.ok()?;
        locked(&self.names).insert(name.to_owned());
        Some(Place {
            name: name.to_owned(),
            names: Arc::clone(&self.names),
            bytes: Arc::clone(&self.bytes),
            _open: open,
            room: None,
        })
    }
}

impl Place {
    /// Takes room for `bytes` of this call's input. Returns whether there
    /// was enough left.
    pub(super) fn keep(&mut self, bytes: usize) -> bool {
        self.room = u32::try_from(bytes)
            .ok()
            .and_then(|bytes| Arc::clone(&self.bytes).try_acquire_many_owned(bytes).ok());
        self.room.is_some()
    }
}

impl Drop for Place {
    /// Lets the call's name be posted again.
    fn drop(&mut self) {
        locked(&self.names).remove(&self.name);
    }
}

/// The names held, also after a thread panicked holding the lock: a name set
/// stays whole.
fn locked(names: &Mutex<HashSet<String>>) -> MutexGuard<'_, HashSet<String>> {
    names.lock().unwrap_or_else(PoisonError::into_inner)
}
