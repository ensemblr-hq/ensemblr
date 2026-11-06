//! The focus handles of a view's own rows (sidebar rows, chat tabs, dock
//! tabs, todos), one per row by key. A view drawn as a cached region draws
//! again only when it notifies, so the set notifies it whenever the
//! keyboard comes onto a row or leaves it: the row's ring and the controls
//! it shows while the keyboard is on it follow the keyboard.

use std::collections::HashMap;
use std::hash::Hash;

use gpui::{Context, FocusHandle, Subscription, Window};

/// One row's handle and what keeps its view told.
struct Kept {
    handle: FocusHandle,
    _watch: [Subscription; 2],
}

/// The handles of a view's rows, by key.
pub(crate) struct FocusSet<K>(HashMap<K, Kept>);

impl<K> Default for FocusSet<K> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<K: Copy + Eq + Hash> FocusSet<K> {
    /// `key`'s handle, made the first time it is asked for.
    pub(crate) fn of<T: 'static>(
        &mut self,
        key: K,
        window: &mut Window,
        cx: &mut Context<'_, T>,
    ) -> FocusHandle {
        self.0
            .entry(key)
            .or_insert_with(|| {
                let handle = cx.focus_handle();
                let came = cx.on_focus_in(&handle, window, |_, _, cx| cx.notify());
                let left = cx.on_focus_out(&handle, window, |_, _, _, cx| cx.notify());
                Kept {
                    handle,
                    _watch: [came, left],
                }
            })
            .handle
            .clone()
    }

    /// `key`'s handle, if it has one.
    pub(crate) fn get(&self, key: &K) -> Option<&FocusHandle> {
        self.0.get(key).map(|kept| &kept.handle)
    }

    /// Forgets the handles of the rows `listed` no longer holds.
    pub(crate) fn keep(&mut self, listed: impl Fn(&K) -> bool) {
        self.0.retain(|key, _| listed(key));
    }
}
