//! Settings in the Main window (ADR 0040): `view` is the screen, with its
//! list of sections, and each section has a pane. `hotkeys` holds the
//! global shortcuts, the send key and the in-app shortcuts; `defaults` what
//! new Tasks start with; `account` this Machine's Account on a Sync server;
//! `network` the hosts a sandbox may reach; `storage` what Concierge and its
//! Tasks keep on disk; `diagnostics` what Concierge, Claude Code and this
//! machine report; `about` the version and who made it. `parts` are the rows
//! and groups every pane is built from, `choices` its radios and pickers.

mod about;
mod account;
pub(crate) mod choices;
mod connectors;
mod defaults;
mod diagnostics;
pub(crate) mod hotkeys;
mod network;
pub(crate) mod parts;
mod storage;
mod view;

#[cfg(test)]
pub(crate) use defaults::confirm as confirm_change;
#[cfg(test)]
pub(crate) use storage::ask_cleanup;
pub(crate) use view::SettingsView;
