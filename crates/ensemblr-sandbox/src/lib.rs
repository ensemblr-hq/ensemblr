//! Runs the whole `claude` process inside an OS sandbox scoped to a Task's
//! Access level (ADR 0004).
//!
//! Every level below Full access is enforced twice, from one description
//! of what it reaches ([`Reach`]):
//!
//! - Layer one: Claude Code settings, passed with `--settings`, deny the
//!   Bash tool at Sandboxed and deny the file tools every path outside the
//!   level's reach.
//! - Layer two: an OS sandbox around the whole process and everything it
//!   starts, MCP servers and hooks included. It shows only what the level
//!   reaches and gives it an empty network, which reaches out only through
//!   a [`Proxy`] the daemon runs, filtered by the level's [`NetworkPolicy`].
//!
//! bubblewrap on Linux, Seatbelt (`sandbox-exec`) on macOS (ADR 0055).
//! Each platform's code lives in its own module behind
//! `#[cfg(target_os = "...")]`; the public API is the same on both. On
//! Linux the `concierge-sandbox-init` binary runs first inside the sandbox:
//! it bridges the proxy into the sandbox's network, then runs `claude`
//! under a seccomp filter that keeps every Unix socket out of its reach and
//! its children's (ADR 0017). On macOS the Seatbelt profile does both: it
//! lets the sandbox connect only to its proxy's port and to no Unix socket.
//!
//! A Connector's program on this computer runs outside the sandbox instead:
//! [`HostedPrograms`] starts it on the host, and `claude` reaches it through
//! a forwarded port and the init's `--pipe` mode (ADR 0056).
//!
//! A read-only Folder is read-only in both layers at every level that
//! reaches Folders. Full access, which otherwise runs without a sandbox,
//! gets one whenever a Task has a read-only Folder: it keeps everything as
//! it is but those Folders, with no proxy and no init (ADR 0093).

mod config;
mod lists;
mod network;
mod places;
mod programs;
mod proxy;
mod reach;
mod rules;
mod sandbox;
mod settings_file;
mod tree;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

pub use config::{Config, ConfigError, ServerException};
pub use lists::ATTACHMENTS;
pub use network::{HostPattern, InvalidHostPattern, NetworkPolicy};
pub use places::{Places, claude_projects_entry};
pub use programs::{HostedProgram, HostedPrograms, OnStarted, random_token};
pub use proxy::{Endpoint, HeadError, Proxy, ProxyError, read_head_bytes};
pub use reach::{
    BROWSER_CONTROL_HOSTS, CLAUDE_HOSTS, CLAUDE_TELEMETRY_HOSTS, CODEX_HOSTS, FOLDER_ACCESS_HOSTS,
    PI_HOSTS, Reach, Root, RootKind,
};
pub use sandbox::{
    PROXY_PORT, Prepared, Sandbox, SandboxError, Unavailable, candidates, is_executable,
};
pub use settings_file::{EditError, HostsEdit, SettingsFile, replace_hosts};
