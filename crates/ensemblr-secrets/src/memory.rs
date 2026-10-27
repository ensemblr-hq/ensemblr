//! The store in this process's memory: tests and the bench.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::{Key, Secret};

/// The secrets, by key.
#[derive(Debug, Default)]
pub(crate) struct Memory {
    held: Mutex<BTreeMap<Key, Secret>>,
}

impl Memory {
    fn held(&self) -> MutexGuard<'_, BTreeMap<Key, Secret>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn get(&self, key: &Key) -> Option<Secret> {
        self.held().get(key).cloned()
    }

    pub(crate) fn set(&self, key: &Key, value: &Secret) {
        self.held().insert(key.clone(), value.clone());
    }

    pub(crate) fn delete(&self, key: &Key) {
        self.held().remove(key);
    }

    pub(crate) fn delete_prefix(&self, prefix: &Key) -> u32 {
        let mut held = self.held();
        let before = held.len();
        held.retain(|key, _| !key.as_str().starts_with(prefix.as_str()));
        u32::try_from(before - held.len()).unwrap_or(u32::MAX)
    }

    pub(crate) fn entries_prefix(&self, prefix: &Key) -> Vec<(Key, Secret)> {
        self.held()
            .iter()
            .filter(|(key, _)| key.as_str().starts_with(prefix.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    }
}
