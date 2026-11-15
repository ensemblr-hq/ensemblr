//! Which Workspace views stay cached across a switch: the most recent few
//! (phase 7 §2.7, Builder B). Switching back to one of them builds no
//! entity and no layout state, which is what keeps a switch under 100 ms
//! (ADR 0108).

use std::collections::VecDeque;

use crate::model::environment::WsKey;

/// How many Workspace views stay cached.
pub(crate) const CACHED: usize = 8;

/// The most recently shown Workspaces, the latest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Recent {
    order: VecDeque<WsKey>,
    cap: usize,
}

impl Default for Recent {
    fn default() -> Self {
        Self::new(CACHED)
    }
}

impl Recent {
    /// None yet, keeping at most `cap` (at least one).
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            order: VecDeque::new(),
            cap: cap.max(1),
        }
    }

    /// `workspace` was shown: it goes first. Answers the one that falls
    /// out of the cache, if any.
    pub(crate) fn touch(&mut self, workspace: WsKey) -> Option<WsKey> {
        self.order.retain(|kept| *kept != workspace);
        self.order.push_front(workspace);
        (self.order.len() > self.cap)
            .then(|| self.order.pop_back())
            .flatten()
    }

    /// `workspace` is gone: deleted, or archived.
    pub(crate) fn forget(&mut self, workspace: WsKey) {
        self.order.retain(|kept| *kept != workspace);
    }

    /// Whether `workspace` is cached.
    #[cfg(test)]
    pub(crate) fn contains(&self, workspace: WsKey) -> bool {
        self.order.contains(&workspace)
    }

    /// The cached Workspaces, the latest first.
    #[cfg(test)]
    pub(crate) fn iter(&self) -> impl Iterator<Item = WsKey> + '_ {
        self.order.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::WorkspaceId;

    use super::Recent;
    use crate::model::environment::{At, UNKNOWN, WsKey};

    fn id(n: u128) -> WsKey {
        At::new(UNKNOWN, WorkspaceId::from_uuid(uuid::Uuid::from_u128(n)))
    }

    #[test]
    fn the_least_recent_falls_out_past_the_cap() {
        let mut recent = Recent::new(2);
        assert_eq!(recent.touch(id(1)), None);
        assert_eq!(recent.touch(id(2)), None);
        assert_eq!(recent.touch(id(3)), Some(id(1)));
        assert_eq!(recent.iter().collect::<Vec<_>>(), [id(3), id(2)]);
    }

    #[test]
    fn showing_one_again_moves_it_first_and_drops_nothing() {
        let mut recent = Recent::new(2);
        recent.touch(id(1));
        recent.touch(id(2));
        assert_eq!(recent.touch(id(1)), None);
        assert_eq!(recent.touch(id(3)), Some(id(2)));
        assert!(recent.contains(id(1)));
    }

    #[test]
    fn a_forgotten_one_leaves() {
        let mut recent = Recent::default();
        recent.touch(id(1));
        recent.forget(id(1));
        assert!(!recent.contains(id(1)));
    }
}
