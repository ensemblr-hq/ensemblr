//! Each sealed entry's parsed text (phase 8, Builder A; the plan's §3.4):
//! one LRU per window of `TextViewState`s by Session, entry and part, each
//! with its content's hash, so a sealed answer is parsed once (the live
//! tail's state moves in when its block seals) and a tab that isn't on
//! screen holds none. Text up to 4 KiB parses as it is made, for an exact
//! first height; longer text parses in the background, its row a skeleton
//! until then.
//!
//! A window shows one tab's timeline, and each [`SessionTimeline`] keeps
//! its own cache, so the cache is per window and keyed by entry and part;
//! the Session is the timeline's. The live tail's text moves in as part 0
//! of the entry that sealed it, which is the part a row asks for an
//! answer's or thinking's text by.
//!
//! [`SessionTimeline`]: super::timeline::SessionTimeline

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use ensemblr_core::timeline::TimelineSeq;
use gpui::{Entity, Subscription};
use gpui_component::text::TextViewState;

/// The most parsed texts one window keeps.
pub(crate) const CAPACITY: usize = 256;

/// The longest text `TextViewState` parses as it is made (gpui-base's
/// `MAX_SYNC_FULL_REPLACE_BYTES`); longer text parses in the background.
pub(crate) const SYNC_BYTES: usize = 4 * 1024;

/// Which text: an entry's row, and which part of it.
pub(crate) type Part = (TimelineSeq, u32);

/// One parsed text.
struct Slot {
    /// Its source's hash.
    hash: u64,
    text: Entity<TextViewState>,
    /// When it was last asked for, on the cache's clock.
    used: u64,
    /// Its parse hasn't landed yet: its row shows a skeleton.
    parsing: bool,
    /// Tells the timeline when the parse lands.
    _parsed: Option<Subscription>,
}

/// The parsed texts of the rows one window drew lately.
#[derive(Default)]
pub(crate) struct RenderCache {
    slots: HashMap<Part, Slot>,
    clock: u64,
}

impl std::fmt::Debug for RenderCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderCache")
            .field("texts", &self.slots.len())
            .field("parsing", &self.parsing())
            .finish_non_exhaustive()
    }
}

impl RenderCache {
    /// The text of `part`, if it was made from a source hashed `hash`.
    pub(crate) fn get(&mut self, part: Part, hash: u64) -> Option<Entity<TextViewState>> {
        self.clock += 1;
        let slot = self.slots.get_mut(&part).filter(|slot| slot.hash == hash)?;
        slot.used = self.clock;
        Some(slot.text.clone())
    }

    /// Keeps `text`, made from a source hashed `hash`, for `part`; the one
    /// asked for longest ago goes past [`CAPACITY`]. `parsed`, while the
    /// parse runs, is what tells when it lands.
    pub(crate) fn put(
        &mut self,
        part: Part,
        hash: u64,
        text: Entity<TextViewState>,
        parsed: Option<Subscription>,
    ) {
        self.clock += 1;
        let slot = Slot {
            hash,
            text,
            used: self.clock,
            parsing: parsed.is_some(),
            _parsed: parsed,
        };
        self.slots.insert(part, slot);
        if self.slots.len() > CAPACITY
            && let Some(oldest) = self
                .slots
                .iter()
                .min_by_key(|(_, slot)| slot.used)
                .map(|(part, _)| *part)
        {
            self.slots.remove(&oldest);
        }
    }

    /// The parse of `part` landed: whether it was one still running.
    pub(crate) fn landed(&mut self, part: Part) -> bool {
        self.slots
            .get_mut(&part)
            .is_some_and(|slot| std::mem::replace(&mut slot.parsing, false))
    }

    /// Whether `part`'s parse is still running.
    pub(crate) fn is_parsing(&self, part: Part) -> bool {
        self.slots.get(&part).is_some_and(|slot| slot.parsing)
    }

    /// How many texts are still parsing.
    pub(crate) fn parsing(&self) -> usize {
        self.slots.values().filter(|slot| slot.parsing).count()
    }

    /// How many texts it holds.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.slots.len()
    }

    /// Drops every text: its tab went off screen.
    pub(crate) fn clear(&mut self) {
        self.slots.clear();
    }
}

/// The hash a source is kept by.
pub(crate) fn hash(source: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    source.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::timeline::TimelineSeq;
    use gpui::{AppContext as _, TestAppContext};
    use gpui_component::text::TextViewState;

    use super::{CAPACITY, RenderCache, hash};

    #[gpui::test]
    fn the_text_asked_for_longest_ago_goes_first(cx: &mut TestAppContext) {
        let mut cache = RenderCache::default();
        let made: Vec<_> = (0..=CAPACITY)
            .map(|_| cx.new(|cx| TextViewState::markdown("a", cx)))
            .collect();
        for (seq, text) in made.iter().take(CAPACITY).enumerate() {
            let seq = TimelineSeq(u64::try_from(seq).unwrap());
            cache.put((seq, 0), hash("a"), text.clone(), None);
        }
        assert!(cache.get((TimelineSeq(0), 0), hash("a")).is_some());
        assert_eq!(
            cache.get((TimelineSeq(0), 0), hash("b")),
            None,
            "another source misses"
        );
        let last = TimelineSeq(u64::try_from(CAPACITY).unwrap());
        cache.put((last, 0), hash("a"), made[CAPACITY].clone(), None);
        assert_eq!(cache.len(), CAPACITY);
        assert!(
            cache.get((TimelineSeq(0), 0), hash("a")).is_some(),
            "used lately, kept"
        );
        assert_eq!(
            cache.get((TimelineSeq(1), 0), hash("a")),
            None,
            "the oldest went"
        );
        cache.clear();
        assert_eq!(cache.len(), 0);
    }
}
