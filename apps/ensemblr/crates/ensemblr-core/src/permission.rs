//! Permission modes (ADR 0109, GLOSSARY): how far a Workspace's agents act
//! without asking, and the daemon's answer to each permission request a
//! Harness sends, as Concierge answers by Approval mode (Concierge ADR
//! 0084).
//!
//! Pure: the daemon canonicalises the paths in [`Place`] and keeps the
//! allowances; this module only decides.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::UserConfig;
use crate::paths::lexical;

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
    /// Reads files: `Read`, `Grep`, `Glob`, `LS`, `NotebookRead`; or
    /// touches only the agent's own state, as `TodoWrite` and
    /// `ExitPlanMode` do.
    Read,
    /// Writes these files: `Edit`, `Write`, `MultiEdit`, `NotebookEdit`.
    Write {
        /// The paths it writes, as the call named them.
        paths: Vec<PathBuf>,
    },
    /// Runs a command: `Bash`, and the tools that start or stop processes.
    Shell {
        /// The program the command runs, when it can be named exactly.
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
/// folder, and where a Claude Code Session keeps its memory, all
/// canonical.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place<'a> {
    /// The Workspace's worktree.
    pub worktree: &'a Path,
    /// Its `.context/` folder.
    pub context: &'a Path,
    /// Claude Code's `projects` folder (`~/.claude/projects`), on a Claude
    /// Code Session: a file under one of its `<project>/memory/` folders is
    /// the agent's own memory, written without asking (ADR 0198).
    pub claude_projects: Option<&'a Path>,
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
    /// The user set the tool's Connector to Ask first for this Session
    /// (ADR 0145): asked in every Permission mode.
    ConnectorAskFirst,
}

/// Why a call was refused without asking: the Permission mode's own, and
/// from phase 11 the gate's (`ensemblr-policy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefuseReason {
    /// The Workspace is Read only.
    ReadOnly,
    /// Plan Mode is on, and the call writes or runs what the read-only
    /// classifier can't vouch for (phase 11).
    PlanMode,
    /// While classifying, a tool Ensemblr can't vouch for: a user MCP tool
    /// not on the trust list, or one it doesn't know.
    Unvouched,
    /// AFK is on: a question, or an action that needs the user's
    /// confirmation.
    Afk,
    /// AFK is on, and the command merges a pull request, forces a push
    /// without a lease, rewrites a commit or answers review threads (ADR
    /// 0197).
    AfkHistory,
    /// A heavy command outside the compute queue.
    ComputeQueue,
    /// A Harness CLI (`codex exec`, `claude -p`, `pi -p`) started from an
    /// agent's shell: agents start other agents only as Ensemblr Sessions
    /// (ADR 0235).
    HarnessLaunch,
    /// A write under a linked directory, which is read-only in every mode.
    LinkedDirectory,
    /// A file write bypasses the shared memory.
    HarnessMemory,
    /// A write from a Session in a Child worktree into the root worktree,
    /// outside its `.context/`, or into another child (ADR 0207).
    OtherWorktree,
    /// `ExitPlanMode` outside Plan Mode.
    NotPlanning,
    /// `EnterPlanMode`: Plan Mode is the user's toggle.
    PlanEnter,
    /// A planning investigator tried to submit a plan or ask the user.
    Descendant,
    /// The gate couldn't judge the call, so it was blocked.
    Unreachable,
    /// The user turned the tool's Connector Off for this Session (ADR
    /// 0145).
    ConnectorOff,
    /// It waited for the user's approval until the Harness would have
    /// given up and let it through, so it was refused (ADR 0145).
    Unanswered,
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

/// Tools that read files.
const READS: [&str; 5] = ["Read", "Grep", "Glob", "LS", "NotebookRead"];
/// Tools that touch only the agent's own state: its task list, its plan
/// mode, a background shell's output, MCP resources. They write nothing,
/// so they count as reads.
const OWN_STATE: [&str; 7] = [
    "TodoWrite",
    "TodoRead",
    "ExitPlanMode",
    "EnterPlanMode",
    "BashOutput",
    "ListMcpResourcesTool",
    "ReadMcpResourceTool",
];
/// Tools that write the file their input names.
const WRITES: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];
/// Tools besides `Bash` and `Monitor`, which run a command, that start or
/// stop processes.
const PROCESSES: [&str; 2] = ["KillShell", "EnterWorktree"];
/// The input keys a write names its file under: Claude Code's, Codex's
/// and Pi's as their drivers report them, then a notebook's.
const PATH_KEYS: [&str; 3] = ["file_path", "notebook_path", "path"];

/// What `tool` called with `input` does.
#[must_use]
pub fn classify(tool: &str, input: &Value) -> ToolClass {
    if READS.contains(&tool) || OWN_STATE.contains(&tool) {
        ToolClass::Read
    } else if WRITES.contains(&tool) {
        let paths = PATH_KEYS
            .iter()
            .find_map(|key| input.get(*key).and_then(Value::as_str))
            .map(PathBuf::from);
        ToolClass::Write {
            paths: paths.into_iter().collect(),
        }
    } else if matches!(tool, "Bash" | "Monitor") {
        let command = input.get("command").and_then(Value::as_str);
        ToolClass::Shell {
            program: command.and_then(program),
        }
    } else if PROCESSES.contains(&tool) {
        ToolClass::Shell { program: None }
    } else if matches!(tool, "Agent" | "Task") {
        ToolClass::Subagent
    } else if matches!(tool, "WebFetch" | "WebSearch") {
        ToolClass::Web
    } else if let Some((server, tool)) = tool
        .strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
        .filter(|(server, tool)| !server.is_empty() && !tool.is_empty())
    {
        ToolClass::Mcp {
            server: server.to_owned(),
            tool: tool.to_owned(),
        }
    } else {
        ToolClass::Other
    }
}

/// First words that run another command, which follows them as arguments:
/// shell keywords, wrappers and the shells themselves. Build tools (`cargo`,
/// `npm`) also run commands, but users allow those on purpose.
/// shortcut: names the common wrappers only; add one here when it turns up.
const RUNNERS: &[&str] = &[
    ".",
    "bash",
    "builtin",
    "caffeinate",
    "chroot",
    "command",
    "coproc",
    "dash",
    "doas",
    "env",
    "eval",
    "exec",
    "fish",
    "flock",
    "ionice",
    "ksh",
    "nice",
    "nohup",
    "script",
    "setsid",
    "sh",
    "source",
    "stdbuf",
    "strace",
    "su",
    "sudo",
    "time",
    "timeout",
    "trap",
    "unbuffer",
    "watch",
    "xargs",
    "zsh",
];

/// The program a shell command runs, when it can be named exactly: the
/// command holds only plain characters ([`plain`]), so it is one simple
/// command, and its first word is a bare name (no path, no `NAME=value`,
/// no quote) that is not one of the [`RUNNERS`]. `None` otherwise, so an
/// allowance for a program never covers what another command runs.
fn program(command: &str) -> Option<String> {
    if !command.chars().all(plain) {
        return None;
    }
    let word = command.split_whitespace().next()?;
    let bare = word
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || "_.+-".contains(character));
    (bare && !RUNNERS.contains(&word)).then(|| word.to_owned())
}

/// A character that can't start another command, expand into one, redirect
/// or open shell syntax (`!`, `(`, `{`, `[[`, `$`, a backtick, `;`, `&`,
/// `|`, `<`, `>`, a newline): letters, digits, spaces, quotes and
/// `-_.,:=/@%+`.
fn plain(character: char) -> bool {
    character.is_ascii_alphanumeric() || " -_.,:=/@%+'\"".contains(character)
}

/// The answer to a call of `class` in a Workspace at `place` under `mode`.
/// `allowed` holds the Session's allowances that match the call: the
/// daemon looks up the call's [`allowance_key`], since `class` doesn't
/// carry the tool's name. Any key in it turns an Ask into an Allow; Read
/// only never consults it.
///
/// | Class | Workspace trusted | Approval required | Read only |
/// |---|---|---|---|
/// | Read, Web | Allow | Allow | Allow |
/// | Write inside the worktree or `.context/` | Allow | Ask | Refuse |
/// | Write to Claude Code's memory | Allow | Allow | Refuse |
/// | Write outside them | Ask (outside) | Ask | Refuse |
/// | Shell, MCP, Subagent, other | Allow | Ask | Refuse |
///
/// A write that names no path, or a path under `~`, counts as outside.
#[must_use]
pub fn decide(
    mode: PermissionMode,
    class: &ToolClass,
    place: &Place<'_>,
    allowed: &BTreeSet<String>,
) -> Decision {
    let asked = match (mode, class) {
        (_, ToolClass::Read | ToolClass::Web) => return Decision::Allow,
        (PermissionMode::ReadOnly, _) => return Decision::Refuse(RefuseReason::ReadOnly),
        (_, ToolClass::Write { paths })
            if !paths.is_empty() && paths.iter().all(|path| place.remembers(path)) =>
        {
            return Decision::Allow;
        }
        (PermissionMode::ApprovalRequired, _) => AskReason::ApprovalRequired,
        (PermissionMode::WorkspaceTrusted, ToolClass::Write { paths }) => {
            if !paths.is_empty() && paths.iter().all(|path| place.holds(path)) {
                return Decision::Allow;
            }
            AskReason::OutsideWorkspace
        }
        (PermissionMode::WorkspaceTrusted, _) => return Decision::Allow,
    };
    if allowed.is_empty() {
        Decision::Ask(asked)
    } else {
        Decision::Allow
    }
}

impl Place<'_> {
    /// Whether `path`, relative to the worktree unless absolute, is inside
    /// the worktree or its `.context/`, read without touching the disk.
    fn holds(&self, path: &Path) -> bool {
        if path.starts_with("~") {
            return false;
        }
        let path = lexical(&self.worktree.join(path));
        path.starts_with(self.worktree) || path.starts_with(self.context)
    }

    /// Whether `path` is a file in one of Claude Code's memory folders,
    /// `<claude_projects>/<project>/memory/…`, read without touching the
    /// disk. Any project's: Claude Code names a worktree's folder after its
    /// main checkout.
    fn remembers(&self, path: &Path) -> bool {
        let Some(projects) = self.claude_projects else {
            return false;
        };
        in_claude_memory(path, self.worktree, projects)
    }
}

/// Whether `path`, relative to `worktree`, is a file under
/// `projects/<project>/memory/`, compared lexically without filesystem access.
#[must_use]
pub fn in_claude_memory(path: &Path, worktree: &Path, projects: &Path) -> bool {
    if path.starts_with("~") {
        return false;
    }
    let path = lexical(&worktree.join(path));
    let Ok(rest) = path.strip_prefix(projects) else {
        return false;
    };
    let mut parts = rest.components();
    parts.next().is_some()
        && parts.next() == Some(Component::Normal("memory".as_ref()))
        && parts.next().is_some()
}

/// What "Allow for this session" remembers for a call of `tool` with
/// `input`: the tool; for `Bash` and `Monitor` the tool and its program
/// (`Bash:git`, phase 6 Q11), or the whole command (`Bash=<command>`)
/// when it has no one program; for a write that leaves `place`, the tool and `:outside`,
/// so allowing a write inside never allows one outside. An MCP tool is its
/// full name, `mcp__<server>__<tool>`.
#[must_use]
pub fn allowance_key(tool: &str, input: &Value, class: &ToolClass, place: &Place<'_>) -> String {
    match class {
        ToolClass::Shell {
            program: Some(program),
        } => format!("{tool}:{program}"),
        ToolClass::Shell { program: None } if matches!(tool, "Bash" | "Monitor") => {
            let command = input.get("command").and_then(Value::as_str);
            format!("{tool}={}", command.unwrap_or_default())
        }
        ToolClass::Write { paths }
            if paths.is_empty() || !paths.iter().all(|path| place.holds(path)) =>
        {
            format!("{tool}:outside")
        }
        _ => tool.to_owned(),
    }
}

/// The mode a Workspace of the Project at `project` runs in under `config`,
/// config.json's fields: its own
/// (`workspace`, from `PermissionModeChanged`), else the last matching
/// `repositoryRules` entry's, else `repositoryDefaults`', else config.json's
/// `security.permissionMode`, else Workspace trusted.
#[must_use]
pub fn effective_mode(
    workspace: Option<PermissionMode>,
    config: &UserConfig,
    project: &Path,
) -> PermissionMode {
    workspace
        .or_else(|| config.rule_value(project, |layer| layer.permission_mode))
        .or(config.repository_defaults.permission_mode)
        .or(config.permission_mode)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod native_memory_tests {
    use super::*;

    /// Checks memory files, traversal, relative paths and neighbouring folders.
    #[test]
    fn memory_folder_boundaries() {
        let projects = Path::new("/home/test/.claude/projects");
        let worktree = Path::new("/work");
        for (path, expected) in [
            ("/home/test/.claude/projects/repo/memory/note.md", true),
            ("../home/test/.claude/projects/repo/memory/note.md", true),
            ("/home/test/.claude/projects/repo/memory/../other.md", false),
            ("/home/test/.claude/projects/repo/memory", false),
            ("/home/test/.claude/projects/repo/memories/note.md", false),
            ("~/.claude/projects/repo/memory/note.md", false),
        ] {
            assert_eq!(
                in_claude_memory(Path::new(path), worktree, projects),
                expected,
                "{path}"
            );
        }
    }
}
