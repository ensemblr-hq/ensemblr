//! The headless daemon (ADR 0003).
//!
//! Owns every Task, every `claude` child process and storage. Runs as a
//! systemd user unit on Linux (a launchd agent on macOS from phase 13); the
//! UIs and the `concierge` CLI connect to it over a local socket and only
//! present what it tells them.
//!
//! - [`Daemon::start`] makes the socket's directory private, binds the
//!   socket and serves clients until [`Daemon::shutdown`]. Only processes
//!   of the same user get past the door: each connection's peer is checked
//!   with `SO_PEERCRED`.
//! - Each Task has one actor that owns its `claude` session. It records
//!   what Claude says in the store (ADR 0007), streams it to the clients
//!   subscribed to the Task, and decides permission requests by the Task's
//!   Approval mode, passing the ones that need the user to the clients.
//! - A permission request nobody is watching waits, and the [`Notifier`]
//!   raises a desktop notification for it.
//!
//! - An Automation is a saved Task definition with a Trigger; each time the
//!   Trigger fires, or someone chooses "Run now", it starts a Run, which is
//!   a Task like any other. The Run's outcome is recorded when its Task's
//!   first turn ends, and the Runs a stopped daemon left open are marked
//!   interrupted when the next one starts.
//! - One trigger engine fires every Trigger (ADR 0021): schedules against
//!   the wall clock, watched Folders through inotify, the local webhook on
//!   127.0.0.1, and login or wake through logind. A schedule fires once for
//!   whatever it missed while the daemon was stopped or the machine slept;
//!   its checkpoint is written with the Run. A Trigger that fires while the
//!   previous Run still works starts nothing. [`Triggers`] swaps the clock,
//!   the login and the power events for tests.
//!
//! - A Task can belong to a Project. It then runs `claude` in the
//!   Project's directory, whose `CLAUDE.md` is the Instructions and whose
//!   Claude Code auto-memory is the Memory (ADR 0006). Every Folder comes
//!   in with `--add-dir`. A Task can move into a Project, to another or
//!   out of one; like a change of level, its `claude` stops and resumes
//!   the same session in its new place.
//! - A Task's first message titles it from its first line, and asks
//!   Claude Code for a title made the way it titles its own sessions,
//!   which replaces the first line unless the user renamed the Task. The
//!   user can pin Tasks and order the pinned ones (ADR 0028).
//! - The daemon keeps one `claude` running for the next plain Chat (Full
//!   access, no Project, Folders or Grants), with the Task id and Scratch
//!   it will have. `Registry::create` hands it over, so that Chat's first
//!   message skips the CLI's startup. Nothing reaches the history until a
//!   Chat takes it, and it is replaced when it exits, ages or its `claude`
//!   changes (ADR 0023). [`WarmSpareSetup`] turns it on; it is off by
//!   default in the library.
//! - Every Task has a Scratch for the files it makes. Its Outputs come from
//!   Claude Code's file tools and a scan of the Scratch around each turn
//!   (ADR 0014).
//!
//! - Every Task runs at its Access level (ADR 0004). Below Full access its
//!   `claude` starts with Claude Code settings that deny what the level
//!   doesn't reach, inside a bubblewrap sandbox that shows only what it
//!   does and reaches the network through a proxy the daemon runs. MCP
//!   servers and hooks share that sandbox; one that fails to start leaves a
//!   notice in the Task's history naming the exception to add. Changing the
//!   level stops `claude`, and the next message resumes the same Claude
//!   Code session inside the new sandbox.
//!
//! - A Task at Full access that holds Computer use gets the
//!   `concierge-computer-use-mcp` server through `--mcp-config`. It
//!   forwards every tool call to the daemon over `computer-use.sock`
//!   beside the daemon's socket, with a token only that launch holds. The
//!   daemon asks a UI for consent once per turn, starts the session only
//!   once a UI shows the overlay, and ends it with the turn, the kill
//!   switch, `StopComputerUse`, or the last UI leaving (ADR 0022).
//!
//! - A Machine signs in to an Account on a Sync server the user runs
//!   (ADR 0065) with a code the server mails. The token it gets lives in
//!   `account.json` in the data directory, readable by the user alone and
//!   never logged. While signed in, the daemon keeps one WebSocket open to
//!   the server, opened again with a growing wait when it drops, and hears
//!   on it when another Machine or the server's operator signs this one
//!   out.

/// Long enough that only a hang runs into it, however busy the machine: what
/// this crate's own tests give a wait for something that happens.
#[cfg(test)]
pub(crate) const PATIENCE: std::time::Duration = std::time::Duration::from_secs(120);

mod account;
mod automation;
mod claude_setup;
mod computer_use;
mod config;
mod connection;
mod connectors;
mod daemon;
mod describe;
mod diagnostics;
mod ensemblr;
mod files;
mod folder;
mod grants;
mod harness;
mod layout;
mod leftovers;
mod media;
mod memory;
mod model_probe;
mod network;
mod notify;
mod options;
mod order;
mod peer;
mod pins;
mod projects;
mod published;
mod registry;
mod remembered;
mod replace;
mod restart;
mod setup_fixes;
mod skills;
mod spare;
mod storage;
mod store;
mod sync;
mod task;
mod updates;

pub use automation::{Clock, PowerEvent, SystemClock};
pub use config::{
    ClaudeSearch, ComputerUseSetup, Config, InstallSetting, LoginSource, PowerSource, Triggers,
    WarmSpareSetup,
};
pub use daemon::{Daemon, StartError};
pub use ensemblr_socket::local::SocketError;
pub use notify::{DesktopNotifier, Need, Notice, Notifier, SilentNotifier};
pub use restart::EXIT_STATUS as RESTART_EXIT_STATUS;

/// Bump when startup recovery can write an event or row the previous release
/// cannot read, or when what the release persists makes rollback unsafe.
const EVENT_FORMAT: u32 = 1;

/// Every format Concierge's daemon writes to its history store and projections.
pub const STORE_FORMATS: ensemblr_update::daemon::StoreFormats =
    ensemblr_update::daemon::StoreFormats::new(&[
        ("history_schema", concierge_store::SCHEMA_VERSION),
        ("history_projection", concierge_store::FOLD_VERSION),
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
