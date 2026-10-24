//! The data scenes draw, fed through `AppState::offline` the way the
//! daemon's answers are (phase 7, Builder B): fixed ids, literal paths, no
//! emoji or CJK (phase 7 §4.2 rule 4).

use crate::state::app::AppState;

/// 10 Projects and 50 Workspaces, one selected, every mark, two that need
/// the user, unread rows, long names.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(super) fn crowded() -> AppState {
    unimplemented!("phase 7, Builder B")
}

/// Connected, no Projects.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(super) fn empty() -> AppState {
    unimplemented!("phase 7, Builder B")
}

/// Still connecting.
pub(super) fn connecting() -> AppState {
    AppState::offline()
}

/// The daemon can't be reached.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(super) fn unreachable() -> AppState {
    unimplemented!("phase 7, Builder B")
}
