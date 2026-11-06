//! The fetches running now, by the chat that asked and the address, so a
//! second request for one waits rather than fetching it again.

use std::collections::HashSet;
use std::fmt;
use std::hash::Hash;
use std::sync::{Mutex, PoisonError};

/// The fetches running now, each by its chat (a Task, a Session) and its
/// address.
pub struct Fetches<K> {
    running: Mutex<HashSet<(K, String)>>,
}

impl<K> Default for Fetches<K> {
    fn default() -> Self {
        Self {
            running: Mutex::new(HashSet::new()),
        }
    }
}

impl<K> fmt::Debug for Fetches<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fetches").finish_non_exhaustive()
    }
}

impl<K: Eq + Hash + Clone> Fetches<K> {
    /// Marks `url` of `chat` as being fetched, or `None` when it already
    /// is. The mark goes when the [`Fetching`] drops.
    pub fn start(&self, chat: K, url: &str) -> Option<Fetching<'_, K>> {
        let key = (chat, url.to_owned());
        let started = self
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.clone());
        // The lock is released by now: dropping a `Fetching` takes it.
        started.then(|| Fetching { fetches: self, key })
    }
}

/// One fetch of [`Fetches`], unmarked when it drops.
pub struct Fetching<'a, K: Eq + Hash> {
    fetches: &'a Fetches<K>,
    key: (K, String),
}

impl<K: Eq + Hash> fmt::Debug for Fetching<'_, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fetching")
            .field("url", &self.key.1)
            .finish()
    }
}

impl<K: Eq + Hash> Drop for Fetching<'_, K> {
    fn drop(&mut self) {
        self.fetches
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.key);
    }
}

#[cfg(test)]
mod tests {
    use super::Fetches;

    #[test]
    fn a_fetch_runs_once_until_it_ends() {
        let fetches = Fetches::<u8>::default();
        let first = fetches.start(1, "https://a.test/x.png");
        assert!(first.is_some());
        assert!(fetches.start(1, "https://a.test/x.png").is_none());
        assert!(
            fetches.start(2, "https://a.test/x.png").is_some(),
            "another chat's"
        );
        drop(first);
        assert!(fetches.start(1, "https://a.test/x.png").is_some());
    }
}
