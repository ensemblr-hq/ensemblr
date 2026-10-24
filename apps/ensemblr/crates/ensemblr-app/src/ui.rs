//! The views. Each renders what `state` holds and sends clicks back; none
//! decides anything (ADR 0105). Each module is one part's (phase 7: A
//! `main_window`, `landing`, `history`, `snapshots`; B `sidebar`, `board`,
//! `status_mark`; phase 9: C `dock`, `terminal`; phase 10's C `review`),
//! and a part's private views go in its own module's directory.

pub(crate) mod board;
pub(crate) mod dock;
pub(crate) mod history;
pub(crate) mod landing;
pub(crate) mod main_window;
pub(crate) mod review;
pub(crate) mod sidebar;
#[cfg(test)]
pub(crate) mod snapshots;
pub(crate) mod status_mark;
pub(crate) mod terminal;
