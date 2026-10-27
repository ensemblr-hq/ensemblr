//! A least-recently-used map bounded by the bytes its values hold, which
//! each insert states. Plan §5: no LRU crate for forty lines.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// Values by key, the least recently used dropped first once their bytes
/// pass the budget.
#[derive(Debug)]
pub(super) struct ByteLru<K, V> {
    budget: usize,
    used: usize,
    tick: u64,
    entries: HashMap<K, (V, usize, u64)>,
    order: BTreeMap<u64, K>,
}

impl<K: Clone + Eq + Hash, V: Clone> ByteLru<K, V> {
    /// Empty, holding at most `budget` bytes.
    pub(super) fn new(budget: usize) -> Self {
        Self {
            budget,
            used: 0,
            tick: 0,
            entries: HashMap::new(),
            order: BTreeMap::new(),
        }
    }

    /// `key`'s value, now the most recently used.
    pub(super) fn get(&mut self, key: &K) -> Option<V> {
        self.tick += 1;
        let (value, _, tick) = self.entries.get_mut(key)?;
        self.order.remove(tick);
        *tick = self.tick;
        self.order.insert(self.tick, key.clone());
        Some(value.clone())
    }

    /// Keeps `value`, `bytes` long, under `key`; one larger than the whole
    /// budget isn't kept.
    pub(super) fn insert(&mut self, key: K, value: V, bytes: usize) {
        self.remove(&key);
        if bytes > self.budget {
            return;
        }
        while self.used + bytes > self.budget
            && let Some((_, oldest)) = self.order.pop_first()
        {
            if let Some((_, size, _)) = self.entries.remove(&oldest) {
                self.used -= size;
            }
        }
        self.tick += 1;
        self.used += bytes;
        self.order.insert(self.tick, key.clone());
        self.entries.insert(key, (value, bytes, self.tick));
    }

    fn remove(&mut self, key: &K) {
        if let Some((_, size, tick)) = self.entries.remove(key) {
            self.used -= size;
            self.order.remove(&tick);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ByteLru;

    #[test]
    fn the_least_recently_used_go_first_once_the_bytes_pass_the_budget() {
        let mut lru = ByteLru::new(10);
        lru.insert("a", 1, 4);
        lru.insert("b", 2, 4);
        assert_eq!(lru.get(&"a"), Some(1), "a is now the most recent");

        lru.insert("c", 3, 4);

        assert_eq!(lru.get(&"b"), None);
        assert_eq!(lru.get(&"a"), Some(1));
        assert_eq!(lru.get(&"c"), Some(3));
        assert_eq!(lru.used, 8);
    }

    #[test]
    fn a_value_over_the_whole_budget_isnt_kept_and_a_new_one_replaces_the_old() {
        let mut lru = ByteLru::new(10);
        lru.insert("a", 1, 11);
        assert_eq!(lru.get(&"a"), None);

        lru.insert("a", 1, 6);
        lru.insert("a", 2, 6);
        assert_eq!(lru.get(&"a"), Some(2));
        assert_eq!(lru.used, 6);
    }
}
