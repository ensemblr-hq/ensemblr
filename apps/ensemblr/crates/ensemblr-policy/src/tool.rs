//! What a tool is, as far as the gate cares, by the names the drivers
//! report (the plan's §1.1 table). Pi and Codex map their tools to Claude
//! Code's names in their drivers (`write`/`edit` to `Write`/`Edit`, a
//! command to `Bash`, already unwrapped from `zsh -lc`), so one table
//! serves the three. A tool none of the rows names is [`ToolKind::Unknown`],
//! which the gate refuses while classifying: a new Claude Code tool fails
//! closed until it is classified.
//!
//! Builder A seeds the Read and Write rows from Claude Code 2.1.309's
//! `Init.tools`, and may reshape this type: only the gate reads it.

use serde_json::Value;

/// A tool's kind, borrowing from its call, so sorting it allocates
/// nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind<'a> {
    /// Reads files or the agent's own state: `Read`, `Grep`, `Glob`, `LS`,
    /// `NotebookRead`, `ToolSearch`, `TaskOutput`, `BashOutput`, MCP
    /// resources, `Skill`.
    Read,
    /// Reads the web: `WebFetch`, `WebSearch`.
    Web,
    /// The agent's own task list: `TodoWrite`, `TaskCreate`, `TaskUpdate`,
    /// `TaskList`, `TaskGet`.
    OwnTasks,
    /// Writes a file: `Edit`, `Write`, `MultiEdit`, `NotebookEdit`.
    Write {
        /// The path it names, if it names one.
        path: Option<&'a str>,
    },
    /// Runs a command: `Bash`, and `Monitor` with its command.
    Shell {
        /// The command line, if it has one.
        command: Option<&'a str>,
    },
    /// Stops a background shell: `KillShell`, `TaskStop`.
    StopShell,
    /// Enters or leaves a worktree: `EnterWorktree`, `ExitWorktree`.
    Worktree,
    /// Starts a sub-agent: `Agent`, `Task`.
    SubAgent,
    /// Asks the user: `AskUserQuestion`, Codex's `requestUserInput`.
    Question,
    /// `ExitPlanMode`, with the plan its input carries.
    PlanExit {
        /// The plan.
        plan: Option<&'a str>,
    },
    /// `EnterPlanMode`.
    PlanEnter,
    /// One of Ensemblr's control tools: `mcp__ensemblr__ensemblr_*`, or
    /// Pi's `ensemblr_*`.
    Control,
    /// A user MCP server's tool, `mcp__<server>__<tool>`.
    Mcp {
        /// Its whole name.
        name: &'a str,
    },
    /// Anything else: a Pi extension's tool, a tool added after the table.
    Unknown {
        /// Its name.
        name: &'a str,
    },
}

/// The kind of `tool` called with `input`.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder A implements"
)]
pub fn kind<'a>(tool: &'a str, input: &'a Value) -> ToolKind<'a> {
    let _ = (tool, input);
    unimplemented!("phase 11, Builder A")
}
