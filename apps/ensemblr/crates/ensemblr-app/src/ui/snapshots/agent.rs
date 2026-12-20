//! Phase 11's scenes: Builder A's in `modes` (composer with Plan on, with
//! AFK on and the tabs tinted, the review pending and refining, the Plan
//! card, the queue's panel queued and running, and its job cards in `queue_card`), Builder C's in `files`
//! (the checkpoint picker, the restore dialog with and without HEAD moved,
//! chips of every kind and the tray, the linked row and its recents).

mod connectors;
mod files;
mod modes;
mod queue_card;

use super::Scene;
use super::surface::Surface;

/// Every phase 11 scene.
pub(super) fn scenes() -> Vec<Scene> {
    let mut scenes = modes::scenes();
    scenes.extend(files::scenes());
    scenes.extend(connectors::scenes());
    scenes.extend(queue_card::scenes());
    scenes
}

/// The phase 11 scenes a pointer opens: the queue's job cards.
pub(super) fn surfaces() -> Vec<Surface> {
    queue_card::surfaces()
}
