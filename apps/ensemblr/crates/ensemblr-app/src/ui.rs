//! The views. Each renders what `state` holds and sends clicks back; none
//! decides anything (ADR 0105). Each module is one part's (phase 7: A
//! `main_window`, `history`, `snapshots`; B `sidebar`, `board`,
//! `status_mark`; phase 9: C `dock`, `terminal`; phase 10's C `review`;
//! phase 15: A and C `settings`, as its module says; C
//! `onboarding`; B `palette`, `shortcuts`, `open_in`, `setup`, `projects`;
//! phase 8: `chat`, the chat tabs; phase 11: A and C `agent`, as its module
//! says), and a part's private views go in its own module's directory.

pub(crate) mod activity_marks;
pub(crate) mod agent;
pub(crate) mod avatar;
pub(crate) mod base_picker;
pub(crate) mod board;
pub(crate) mod chat;
#[cfg(test)]
mod contrast;
pub(crate) mod control;
pub(crate) mod create_from;
pub(crate) mod destructive;
pub(crate) mod dock;
pub(crate) mod environments;
pub(crate) mod field_fault;
pub(crate) mod fix_controls;
pub(crate) mod fixed_top;
pub(crate) mod fleet;
mod focus_set;
pub(crate) mod folder_browser;
pub(crate) mod forge_mark;
pub(crate) mod history;
pub(crate) mod integrations;
pub(crate) mod issue_links;
mod keyboard;
pub(crate) mod lockup;
pub(crate) mod main_window;
pub(crate) mod model_picks;
pub(crate) mod move_to;
pub(crate) mod onboarding;
pub(crate) mod open_in;
pub(crate) mod palette;
pub(crate) mod pickup_mark;
pub(crate) mod projects;
mod reveal;
pub(crate) mod review;
pub(crate) mod settings;
pub(crate) mod setup;
pub(crate) mod shortcuts;
pub(crate) mod sidebar;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod snapshots;
#[cfg(test)]
mod source_scan;
pub(crate) mod status_mark;
pub(crate) mod terminal;
#[cfg(test)]
mod testing;
pub(crate) mod worktree_marks;
