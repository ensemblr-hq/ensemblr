//! What the code surface keeps between documents: the sides' texts by
//! content hash, so a diff opened again asks for none of them (`have`),
//! and a small least-recently-used map both caches share.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Arc;

use ensemblr_core::review::ContentHash;
use gpui::{App, Global};

/// How many bytes of text the app keeps: some 75 sides of a 12,000-line
/// file, or thousands of ordinary ones. The plan's §3.1 said 128 MiB, a
/// third of the app's RSS budget (ADR 0108).
const TEXT_BUDGET: usize = 32 * 1024 * 1024;

/// A map that forgets what was used longest ago once its entries cost
/// more than its budget.
#[derive(Debug)]
pub(crate) struct Lru<K, V> {
    entries: HashMap<K, (V, usize, u64)>,
    budget: usize,
    spent: usize,
    clock: u64,
}

impl<K: Eq + Hash + Clone, V: Clone> Lru<K, V> {
    /// An empty map that holds entries costing `budget` in all.
    pub(crate) fn new(budget: usize) -> Self {
        Self {
            entries: HashMap::new(),
            budget,
            spent: 0,
            clock: 0,
        }
    }

    /// `key`'s value, now the most recently used.
    pub(crate) fn get(&mut self, key: &K) -> Option<V> {
        self.clock += 1;
        let clock = self.clock;
        self.entries.get_mut(key).map(|(value, _, used)| {
            *used = clock;
            value.clone()
        })
    }

    /// Whether `key` is held, without using it.
    pub(crate) fn contains(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }

    /// Holds `value` under `key` at `cost`, forgetting the least recently
    /// used until the rest fit. A value over the whole budget isn't held.
    pub(crate) fn put(&mut self, key: K, value: V, cost: usize) {
        if cost > self.budget {
            return;
        }
        self.clock += 1;
        if let Some((_, old, _)) = self.entries.insert(key, (value, cost, self.clock)) {
            self.spent -= old;
        }
        self.spent += cost;
        while self.spent > self.budget {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (_, _, used))| *used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some((_, cost, _)) = self.entries.remove(&oldest) {
                self.spent -= cost;
            }
        }
    }
}

/// The texts the app holds, by content.
#[derive(Debug)]
pub(crate) struct TextCache(Lru<ContentHash, Arc<str>>);

impl Global for TextCache {}

impl TextCache {
    /// `hash`'s text, if held.
    pub(crate) fn get(hash: ContentHash, cx: &mut App) -> Option<Arc<str>> {
        cx.default_global::<Self>().0.get(&hash)
    }

    /// Whether `hash`'s text is held.
    pub(crate) fn has(hash: ContentHash, cx: &mut App) -> bool {
        cx.default_global::<Self>().0.contains(&hash)
    }

    /// Holds `text` as `hash`'s.
    pub(crate) fn put(hash: ContentHash, text: Arc<str>, cx: &mut App) {
        let cost = text.len();
        cx.default_global::<Self>().0.put(hash, text, cost);
    }
}

impl Default for TextCache {
    fn default() -> Self {
        Self(Lru::new(TEXT_BUDGET))
    }
}

#[cfg(test)]
mod tests {
    use super::Lru;

    #[test]
    fn the_least_recently_used_goes_first_once_over_budget() {
        let mut lru = Lru::new(10);
        lru.put("a", 1, 4);
        lru.put("b", 2, 4);
        assert_eq!(lru.get(&"a"), Some(1));
        lru.put("c", 3, 4);
        assert_eq!(lru.get(&"b"), None);
        assert_eq!(lru.get(&"a"), Some(1));
        assert_eq!(lru.get(&"c"), Some(3));
    }

    #[test]
    fn a_value_over_the_whole_budget_isnt_held_and_a_put_again_costs_once() {
        let mut lru = Lru::new(10);
        lru.put("big", 1, 11);
        assert!(!lru.contains(&"big"));
        lru.put("a", 1, 6);
        lru.put("a", 2, 6);
        assert_eq!(lru.get(&"a"), Some(2));
        lru.put("b", 3, 4);
        assert!(lru.contains(&"a") && lru.contains(&"b"));
    }
}
