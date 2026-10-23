//! Computer use: Claude sees the screen and drives the pointer and the
//! keyboard (ADR 0008, ADR 0022, ADR 0069).
//!
//! This crate holds everything about Computer use that isn't a session's
//! policy, which stays in the daemon:
//!
//! - [`tool`]: the tools Claude gets (`screenshot`, `pointer_move`,
//!   `click`, `type_text`, `key`), their JSON schemas and their arguments.
//!   Coordinates are in screenshot pixels; the backend scales them to the
//!   screen.
//! - [`mcp`]: a hand-written MCP server over JSON-RPC 2.0, one message per
//!   line, that answers `initialize`, `tools/list`, `tools/call` and `ping`
//!   and hands each tool call to a [`ToolHandler`].
//! - [`Backend`] and [`BackendSession`]: what captures the screen and
//!   injects input. [`FakeBackend`] records what it is asked; the Linux
//!   portal backend lives in `linux`, the macOS one (`ScreenCaptureKit` and
//!   `CGEvent`) in `macos`. Both turn frames into screenshots the same way
//!   (`frame`).
//! - [`KillSwitch`]: the hotkey that ends a session whatever Claude does.
//! - [`Driver`]: runs tool calls against a backend session.
//! - [`wire`] and [`Forwarder`]: how `concierge-computer-use-mcp`, the
//!   binary `claude` starts over stdio, forwards every call to the daemon.
//!   The binary captures and injects nothing itself.

mod backend;
mod driver;
mod fake;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod frame;
pub mod keys;
mod kill_switch;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod mcp;
mod shim;
pub mod tool;
mod unavailable;
pub mod wire;

use std::sync::Arc;

pub use backend::{Backend, BackendError, BackendSession, BoxFuture, Screenshot};
pub use driver::Driver;
pub use fake::{FAKE_TRIGGER, FakeBackend, FakeCall, FakeKillSwitch};
pub use kill_switch::{Armed, KillSwitch, KillSwitchError};
pub use mcp::{McpServer, ToolHandler};
pub use shim::{Forwarder, ShimError};
pub use tool::{Button, ToolCall, ToolFailure, ToolOutput};
pub use unavailable::{UnavailableBackend, UnavailableKillSwitch};

/// The name the MCP server goes by in Claude Code's configuration, and so
/// the prefix of its tools: `mcp__concierge-computer-use__screenshot`.
pub const SERVER_NAME: &str = "concierge-computer-use";

/// The binary `claude` starts, installed next to the daemon.
pub const MCP_BINARY: &str = "concierge-computer-use-mcp";

// What runs Computer use here: the portals on Linux, ScreenCaptureKit and
// an event tap on macOS.
#[cfg(target_os = "linux")]
use linux::{PortalBackend as PlatformBackend, PortalKillSwitch as PlatformKillSwitch};
#[cfg(target_os = "macos")]
use macos::{EventTapKillSwitch as PlatformKillSwitch, MacBackend as PlatformBackend};

/// Why Computer use refuses on any other platform.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
const UNSUPPORTED: &str = "Computer use isn't available on this platform yet.";

/// This platform's backend.
#[must_use]
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn platform_backend() -> Arc<dyn Backend> {
    Arc::new(PlatformBackend::new())
}

/// This platform's backend.
#[must_use]
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn platform_backend() -> Arc<dyn Backend> {
    Arc::new(UnavailableBackend::new(UNSUPPORTED))
}

/// This platform's kill switch.
#[must_use]
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn platform_kill_switch() -> Arc<dyn KillSwitch> {
    Arc::new(PlatformKillSwitch::new())
}

/// This platform's kill switch.
#[must_use]
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn platform_kill_switch() -> Arc<dyn KillSwitch> {
    Arc::new(UnavailableKillSwitch::new(UNSUPPORTED))
}
