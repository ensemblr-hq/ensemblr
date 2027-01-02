//! GPUI entities that keep the model current through `ensemblr-client`
//! and send the user's requests to the daemon; they decide nothing. Each
//! module is one part's (phase 7: B `app`, `workspace`, `board`,
//! `fake_daemon` for tests; A `layout`; phase 9: C `terminal`, `dock`;
//! phase 10's C `review`). Phase 15: the lead's `prefs`, the
//! global holding C's `config`, `appearance` and `onboarding` and B's
//! `setup`, `palette` and `open_in`; A `repo_settings`. Phase 8: `chat`,
//! the chat tabs).

pub(crate) mod agent;
pub(crate) mod app;
pub(crate) mod appearance;
pub(crate) mod ask;
pub(crate) mod automation_machines;
pub(crate) mod automation_notices;
pub(crate) mod automation_overview;
pub(crate) mod automations;
pub(crate) mod blobs;
pub(crate) mod board;
pub(crate) mod chat;
pub(crate) mod config;
pub(crate) mod control;
pub(crate) mod dictation;
pub(crate) mod dock;
pub(crate) mod environments;
#[cfg(test)]
pub(crate) mod fake_daemon;
pub(crate) mod fleet;
pub(crate) mod folders;
pub(crate) mod issue_links;
pub(crate) mod issues;
mod kaneo;
pub(crate) mod language;
pub(crate) mod layout;
pub(crate) mod linear;
pub(crate) mod linear_script;
pub(crate) mod memory;
pub(crate) mod moving;
pub(crate) mod onboarding;
pub(crate) mod open_in;
pub(crate) mod palette;
pub(crate) mod pickup_choices;
pub(crate) mod prefs;
pub(crate) mod refresh;
pub(crate) mod repo_settings;
pub(crate) mod review;
pub(crate) mod retry;
pub(crate) mod secrets;
pub(crate) mod setup;
pub(crate) mod shared;
pub(crate) mod terminal;
pub(crate) mod toast;
pub(crate) mod trackers;
pub(crate) mod work_on_issue;
pub(crate) mod workspace;

pub(crate) mod updates;
