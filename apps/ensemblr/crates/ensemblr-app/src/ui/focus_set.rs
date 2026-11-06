//! The focus handles of a view's own rows (sidebar rows, chat tabs), one
//! per row by key, kept by the view so it can ask whether the keyboard is
//! on a row (`ensemblr_ui::focus::keyboard_within`) and move it there. A
//! focus change redraws the whole window, cached regions too, so the view
//! needn't notify for the ring.

use std::collections::HashMap;
use std::hash::Hash;

use gpui::{App, FocusHandle};

/// The handles of a view's rows, by key.
pub(crate) struct FocusSet<K>(HashMap<K, FocusHandle>);

impl<K> Default for FocusSet<K> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<K: Copy + Eq + Hash> FocusSet<K> {
    /// `key`'s handle, made the first time it is asked for.
    pub(crate) fn of(&mut self, key: K, cx: &mut App) -> FocusHandle {
        self.0
            .entry(key)
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    /// `key`'s handle, if it has one.
    pub(crate) fn get(&self, key: &K) -> Option<&FocusHandle> {
        self.0.get(key)
    }

    /// Forgets the handles of the rows `listed` no longer holds.
    pub(crate) fn keep(&mut self, listed: impl Fn(&K) -> bool) {
        self.0.retain(|key, _| listed(key));
    }
}
