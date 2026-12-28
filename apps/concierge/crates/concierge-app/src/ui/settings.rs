//! Settings in the Main window (ADR 0040): `view` is the screen, with its
//! list of sections, and each section has a pane. `general` holds whether
//! the app opens at login (ADR 0081); `hotkeys` the global shortcuts, the send key and the in-app shortcuts; `defaults` what
//! new Tasks start with; `account` this Machine's Account on a Sync server;
//! `skills` the Concierge Skills every agent gets, beside each agent's own;
//! `network` the hosts a sandbox may reach; `storage` what Concierge and its
//! Tasks keep on disk; `diagnostics` what Concierge, Claude Code and this
//! machine report; `about` the version and who made it. `parts` are the rows
//! and groups every pane is built from, `ensemblr_ui::settings_parts::choices`, which Ensemblr's Settings use too
//! (ADR 0116), their radios and pickers.

mod about;
mod account;
mod connectors;
mod defaults;
mod diagnostics;
mod dictation;
mod ensemblr;
mod general;
pub(crate) mod hotkeys;
mod language;
mod network;
pub(crate) mod parts;
mod skills;
mod storage;
mod view;

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use defaults::confirm as confirm_change;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use storage::{ask_cleanup, ask_delete_selected};
pub(crate) use view::SettingsView;
