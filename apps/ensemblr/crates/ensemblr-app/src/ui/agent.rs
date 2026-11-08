//! Phase 11's views: Builder A's in `modes` (the Plan and AFK toggles, the
//! AFK tab tint and composer border, the plan's review bar and card, the
//! compute queue's panel), Builder C's in `files` (the attach and link
//! button, the linked row, the checkpoint picker and the restore dialog,
//! the prompt's Restore item). Each enters the views phase 7 and 8 own
//! through one call there, which step 0 wired; each answers nothing (or
//! `None`) until its Builder draws it.

pub(crate) mod connectors;
pub(crate) mod files;
pub(crate) mod modes;
