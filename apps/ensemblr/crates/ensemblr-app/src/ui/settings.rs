//! Settings, over the whole window (phase 15 §1.1, §3): the sidebar's place
//! holds its nav, You panes over Repository panes, and the content panel
//! one pane, a centred column of rows edited in place. Each module is one
//! part's:
//!
//! - `view`: [`SettingsView`], the nav and the pane, Back and Escape (C);
//!   `nav`: the nav's groups and the Project picker (C); `row`: a setting's
//!   row with its badge, lock and diagnostic, which every pane
//!   builds from (C);
//! - `pane`: the registry that builds each pane the first time it shows
//!   (the lead's);
//! - the You panes, one module each (C), `confirm_root` the root's
//!   confirmation (C), and `integrations`, whose body phase 14 brings;
//! - `repo`: the Repository panes (A), `repo::secrets` phase 14's body.
//!
//! It is Concierge's Settings (ADR 0116) but for one call: the nav takes
//! the sidebar's 292 px rather than a second list inside the panel, which
//! at the 960 px minimum would leave the rows about 450.

mod about;
mod appearance;
pub(crate) mod automations;
mod confirm_root;
pub(crate) mod copy_settings;
mod diagnostics;
mod dictation;
mod environment;
mod environments;
mod experimental;
mod fleet;
mod forges;
mod general;
mod git;
pub(crate) mod harnesses;
pub(crate) mod header;
mod integrations;
pub(crate) mod memory;
mod models;
mod nav;
pub(crate) mod pane;
pub(crate) mod repo;
pub(crate) mod row;
mod shortcuts;
mod tabs;
mod view;

pub(crate) use view::SettingsView;
