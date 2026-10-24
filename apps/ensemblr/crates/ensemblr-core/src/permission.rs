//! Permission modes (ADR 0109, GLOSSARY): how far a Workspace's agents act
//! without asking, and the daemon's answer to each permission request a
//! Harness sends, as Concierge answers by Approval mode (Concierge ADR
//! 0084).
//!
//! Pure: the daemon canonicalises the paths in [`Place`] and keeps the
//! allowances; this module only decides.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::UserConfig;

/// How far a Workspace's agents act without asking. Per Workspace
/// (phase 6 Q2), written as config.json writes it.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionMode {
    /// Work inside the Workspace runs freely; leaving it asks.
    #[default]
    WorkspaceTrusted,
    /// Every write asks first.
    ApprovalRequired,
    /// Nothing writes.
    ReadOnly,
}

impl PermissionMode {
    /// Every mode, the most trusting first.
    pub const ALL: [Self; 3] = [
        Self::WorkspaceTrusted,
        Self::ApprovalRequired,
        Self::ReadOnly,
    ];
}

/// What a tool call does, as far as a Permission mode cares, from its
/// Claude Code name (every driver reports Claude's names, ADR 0087, 0089).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolClass {
    /// Reads files: `Read`, `Grep`, `Glob`, `LS`, `NotebookRead`.
    Read,
    /// Writes these files: `Edit`, `Write`, `MultiEdit`, `NotebookEdit`.
    Write {
        /// The paths it writes, as the call named them.
        paths: Vec<PathBuf>,
    },
    /// Runs a command: `Bash`, and the tools that start or stop processes.
    Shell {
        /// The command's first word, when it has one.
        program: Option<String>,
    },
    /// An MCP server's tool, `mcp__<server>__<tool>`.
    Mcp {
        /// The server.
        server: String,
        /// The tool.
        tool: String,
    },
    /// Starts a Subagent: `Agent`, `Task`.
    Subagent,
    /// Reads the web: `WebFetch`, `WebSearch`.
    Web,
    /// Anything else.
    Other,
}

/// Where a Workspace's agents work: the worktree and its `.context/`
/// folder, both canonical.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place<'a> {
    /// The Workspace's worktree.
    pub worktree: &'a Path,
    /// Its `.context/` folder.
    pub context: &'a Path,
}

/// The daemon's answer to one permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Let it run.
    Allow,
    /// Ask the user.
    Ask(AskReason),
    /// Refuse it without asking.
    Refuse(RefuseReason),
}

/// Why the user is asked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskReason {
    /// The Workspace is Approval required.
    #[default]
    ApprovalRequired,
    /// The call writes outside the Workspace.
    OutsideWorkspace,
}

/// Why a call was refused without asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefuseReason {
    /// The Workspace is Read only.
    ReadOnly,
}

/// The user's answer to a permission request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalAnswer {
    /// Run it, this once.
    Allow,
    /// Run it, and the same kind of call for the rest of the Session
    /// ([`allowance_key`]).
    AllowForSession,
    /// Don't run it.
    Deny,
}

/// What `tool` called with `input` does.
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder B implements")]
pub fn classify(tool: &str, input: &Value) -> ToolClass {
    let _ = (tool, input);
    unimplemented!("phase 6, Builder B")
}

/// The answer to a call of `class` in a Workspace at `place` under `mode`.
/// A key of `allowed` ([`allowance_key`]) turns an Ask into an Allow; Read
/// only never consults it.
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder B implements")]
pub fn decide(
    mode: PermissionMode,
    class: &ToolClass,
    place: &Place<'_>,
    allowed: &BTreeSet<String>,
) -> Decision {
    let _ = (mode, class, place, allowed);
    unimplemented!("phase 6, Builder B")
}

/// What "Allow for this session" remembers for a call of `tool`: the tool,
/// or for `Bash` the tool and its program (`Bash:git`, phase 6 Q11).
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder B implements")]
pub fn allowance_key(tool: &str, class: &ToolClass) -> String {
    let _ = (tool, class);
    unimplemented!("phase 6, Builder B")
}

/// The mode a Workspace of the Project at `project` runs in: its own
/// (`workspace`, from `PermissionModeChanged`), else the last matching
/// `repositoryRules` entry's, else `repositoryDefaults`', else config.json's
/// `security.permissionMode`, else Workspace trusted.
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder B implements")]
pub fn effective_mode(
    workspace: Option<PermissionMode>,
    config: &UserConfig,
    project: &Path,
) -> PermissionMode {
    let _ = (workspace, config, project);
    unimplemented!("phase 6, Builder B")
}
