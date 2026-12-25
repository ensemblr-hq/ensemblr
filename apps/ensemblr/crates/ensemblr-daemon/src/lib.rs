//! Ensemblr's headless daemon, one per user (ADR 0105). It owns Projects
//! and Workspaces; its clients only present what it tells them. It keeps
//! its state in its own places (ADR 0106) and reads Ensemblr 0.2's files as
//! they are (ADR 0107).
//!
//! [`Daemon::start`] opens the daemon's state and listens on its socket;
//! `main.rs` wraps it. Its parts reach each other through one `Shared`:
//!
//! - the server: `daemon`, `socket`, `connection`, and `outbox`, through
//!   which every frame reaches a client;
//! - the lifecycle: `config`, `spawn`, `store`, `state`, `files`,
//!   `user_config`, `settings`, `gh`, `git::cli`, `projects`, `workspaces`,
//!   and `ops`, which answers requests;
//! - what clients see change: `git::read`, `watch`, `stats`, `hub`, and
//!   `live`, which serves subscriptions;
//! - Sessions (phase 5, which phase 6 extends): `sessions`, which runs a
//!   Harness per Session and turns its events into timeline entries and
//!   live blocks, `fake`, which reads the fake Harness's switches, and
//!   `metrics`, the counters `Request::Metrics` reads.
//! - Terminals (phase 9): `terminals`, the one service that starts the
//!   dock's Shells and setup and run scripts.
//! - Review, diff and pull requests (phase 10): `review`, with its own
//!   subscriptions, records and GitHub monitor.
//! - Phase 15: `settings_ops`, which routes `Request::Settings` to
//!   `user_config` (the one writer of `config.json`), `root`,
//!   `repo_settings`, `setup`, `diagnostics`, `palette`, `open_in` and
//!   `quick_start`.
//! - The chat tab (phase 8): `chat_tab`, which routes its requests, and
//!   `attachments`, the store; the file index is `files::index`.
//! - Phase 11: `agent`, which routes `Request::Agent` and keeps its parts'
//!   state; `sessions::{modes, gate}`, `plans`, `compute_queue` and `power`
//!   (Builder B); `checkpoints` and `links` (Builder C).
//! - Phase 19: `workspace_bundle`, the Workspace bundle a Move builds and
//!   restores (ADR 0189); Workspace sync is gone.
//! - Phase 19's Move: `moves`, which answers `Request::Move` for the source
//!   and the target of a Workspace's move (ADR 0194).
//! - Phase 14: `integrations`, which routes `Request::Integrations` and
//!   keeps its parts' state: the keyring, Secret rows and Infisical
//!   (Builder A), Linear and the Integrations feed (Builder B), the
//!   Backlog's Tracker issues (Builder C).
//!
//! The crate's `recursion_limit` is 256, not rustc's default 128: on Linux,
//! laying out the futures that hold `ops::handle` went past 128 once the
//! automation handlers joined it (phase 31). Boxing the router cut the depth
//! on macOS by about 20; the limit covers Linux, where it wasn't measured.

#![recursion_limit = "256"]

/// Long enough that only a hang runs into it, however busy the machine: what
/// this crate's own tests give a wait for something that happens.
#[cfg(test)]
pub(crate) const PATIENCE: std::time::Duration = std::time::Duration::from_secs(120);

#[cfg(target_os = "linux")]
mod appimage_cleanup;

mod agent;
mod agent_mark;
mod attachments;
mod automation;
mod avatars;
mod blobs;
mod chat_tab;
mod checkpoints;
mod compute_queue;
mod config;
mod connection;
mod connectors;
mod context_files;
mod continued;
mod control;
mod cutover;
mod daemon;
mod diagnostics;
mod dictation;
mod environment;
mod fake;
mod files;
mod fleet;
mod folders;
mod forge;
mod gh;
mod git;
mod glab;
mod hub;
mod integrations;
mod leftovers;
mod links;
mod live;
mod media;
mod metrics;
#[expect(
    dead_code,
    reason = "phase 19 part C's source and target fill the Move's stubs in"
)]
mod moves;
mod open_in;
mod ops;
mod outbox;
mod palette;
mod plans;
mod power;
mod projects;
mod quick_start;
mod repo_settings;
mod review;
mod root;
mod sessions;
mod settings;
mod settings_ops;
mod setup;
mod shared;
mod spawn;
mod state;
mod stats;
mod store;
mod summaries;
mod terminals;
#[doc(hidden)]
pub mod testing;
mod updates;
mod uploads;
mod user_config;
mod watch;
#[expect(
    dead_code,
    reason = "phase 19 part C's Move builds and restores the Workspace bundle"
)]
mod workspace_bundle;
mod workspaces;

pub use config::{Config, Homes, Installs};
pub use daemon::Daemon;
pub use fake::{FakeEnvError, fake_from_env, fake_from_env_for};
pub use integrations::{IntegrationsConfig, StoreChoice};
pub use shared::StartError;

/// Bump when startup recovery can write an event or row the previous release
/// cannot read, or when what the release persists makes rollback unsafe.
const EVENT_FORMAT: u32 = 4;

/// Every format Ensemblr's daemon can write when opening and running its store.
pub const STORE_FORMATS: ensemblr_update::daemon::StoreFormats =
    ensemblr_update::daemon::StoreFormats::new(&[
        ("history_schema", store::SCHEMA_VERSION),
        ("events", EVENT_FORMAT),
    ]);

/// Replaces the daemon using `relaunch`. Failed exec recovery takes the
/// original socket lock first and then the data lock, without waiting.
///
/// # Errors
///
/// The daemon could not replace itself or safely recover the update.
pub fn relaunch_update(relaunch: ensemblr_update::daemon::Relaunch) -> std::io::Result<()> {
    relaunch.run(|socket, data| {
        let socket =
            ensemblr_socket::local::SocketLock::take(socket).map_err(std::io::Error::other)?;
        let data = ensemblr_socket::local::DataLock::take(data).map_err(std::io::Error::other)?;
        Ok((socket, data))
    })
}
