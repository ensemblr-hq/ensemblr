//! What each app's dictation state keeps the same way: where it is, the
//! composer that started it, and the timer that reads it again while it
//! runs. The phases stay each app's own.

use gpui::{EntityId, Task};

/// A dictation's phases, as an app names them.
pub trait Stage {
    /// Nothing going on.
    const IDLE: Self;

    /// Whether what is going on stops once the composer that started it is
    /// gone. What goes on without it carries on.
    fn stops_without_owner(&self) -> bool;
}

/// Where a dictation is, the composer that started it, and its timer.
#[derive(Debug)]
pub struct Hold<P> {
    /// Where it is.
    pub phase: P,
    /// The composer the words go to.
    pub owner: Option<EntityId>,
    /// Reads the dictation again while it runs.
    pub ticking: Option<Task<()>>,
}

impl<P: Stage> Default for Hold<P> {
    fn default() -> Self {
        Self {
            phase: P::IDLE,
            owner: None,
            ticking: None,
        }
    }
}

impl<P: Stage> Hold<P> {
    /// Whether `owner` started what is going on.
    #[must_use]
    pub fn is_owned_by(&self, owner: EntityId) -> bool {
        self.owner == Some(owner)
    }

    /// Back to nothing going on, the timer stopped.
    pub fn go_idle(&mut self) {
        self.phase = P::IDLE;
        self.ticking = None;
    }

    /// `owner` is gone: what it started stops, unless it goes on without
    /// it. Whether `owner` held it, so what shows changed.
    pub fn release(&mut self, owner: EntityId) -> bool {
        if !self.is_owned_by(owner) {
            return false;
        }
        self.owner = None;
        if self.phase.stops_without_owner() {
            self.go_idle();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use gpui::EntityId;

    use super::{Hold, Stage};

    #[derive(Debug, PartialEq)]
    enum Phase {
        Idle,
        Recording,
        Downloading,
    }

    impl Stage for Phase {
        const IDLE: Self = Self::Idle;

        fn stops_without_owner(&self) -> bool {
            matches!(self, Self::Recording)
        }
    }

    fn held(phase: Phase, owner: u64) -> Hold<Phase> {
        Hold {
            phase,
            owner: Some(EntityId::from(owner)),
            ticking: None,
        }
    }

    #[test]
    fn releasing_the_owner_stops_what_needs_it_and_keeps_what_doesnt() {
        let mut recording = held(Phase::Recording, 1);
        assert!(recording.release(EntityId::from(1)));
        assert_eq!((recording.phase, recording.owner), (Phase::Idle, None));

        let mut downloading = held(Phase::Downloading, 1);
        assert!(downloading.release(EntityId::from(1)));
        assert_eq!(
            (downloading.phase, downloading.owner),
            (Phase::Downloading, None)
        );
    }

    #[test]
    fn releasing_another_composer_changes_nothing() {
        let mut recording = held(Phase::Recording, 1);
        assert!(!recording.release(EntityId::from(2)));
        assert_eq!(recording.phase, Phase::Recording);
        assert!(recording.is_owned_by(EntityId::from(1)));
    }
}
