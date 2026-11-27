//! Every word the UI shows (ADR 0115: English first, one module, the
//! daemon sends codes): one function per thing named, one match arm per
//! code, so a new code doesn't compile until it has its words. The tray,
//! the menus, the palette and the notifications use the same functions.

pub(crate) mod agent;
pub(crate) mod appearance;
pub(crate) mod base_picker;
pub(crate) mod board;
pub(crate) mod chat;
pub(crate) mod child_worktrees;
pub(crate) mod commands;
pub(crate) mod config_diag;
pub(crate) mod control;
pub(crate) mod control_calls;
pub(crate) mod copy;
pub(crate) mod create_from;
pub(crate) mod cutover;
pub(crate) mod dictation;
pub(crate) mod environments;
pub(crate) mod failures;
pub(crate) mod fixes;
pub(crate) mod fleet;
pub(crate) mod folders;
pub(crate) mod integrations;
pub(crate) mod moving;
pub(crate) mod notices;
pub(crate) mod onboarding;
pub(crate) mod open_in;
pub(crate) mod palette;
pub(crate) mod picker;
pub(crate) mod repo_settings;
pub(crate) mod review;
pub(crate) mod settings;
pub(crate) mod settings_rows;
pub(crate) mod setup;
pub(crate) mod shell;
pub(crate) mod shortcuts;
pub(crate) mod sidebar;
pub(crate) mod terminals;
pub(crate) mod tray;
pub(crate) mod work_state;
pub(crate) mod activity_marks;
pub(crate) mod worktree_marks;

#[cfg(test)]
mod case;
