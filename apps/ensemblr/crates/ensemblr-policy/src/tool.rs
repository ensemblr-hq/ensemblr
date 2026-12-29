//! What a tool is, as far as the gate cares, by the names the drivers
//! report (the plan's §1.1 table). Pi and Codex map their tools to Claude
//! Code's names in their drivers (`write`/`edit` to `Write`/`MultiEdit`, a
//! command to `Bash`, already unwrapped from `zsh -lc`, a question to
//! `AskUserQuestion`), so one table serves the three. A tool none of the
//! rows names is [`ToolKind::Unknown`], which the gate refuses while
//! classifying: a new Claude Code tool fails closed until it is classified.
//!
//! The rows are seeded from the tools Claude Code 2.1.310's bundle defines
//! (its `isReadOnly` answers checked for the reads): what it has besides
//! (`Workflow`, `CronCreate`, `SendMessage`, `RemoteTrigger`,
//! `PushNotification`, `PowerShell`, …) stays unknown.

use serde_json::Value;

/// A tool's kind, borrowing from its call, so sorting it allocates
/// nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind<'a> {
    /// Reads files or the agent's own state: `Read`, `Grep`, `Glob`, `LS`,
    /// `NotebookRead`, `LSP`, `ToolSearch`, `TaskOutput`, `BashOutput`,
    /// MCP resources. Not `Skill`: what a skill tells the agent is a
    /// repository's to write, so it is unknown and needs the user's trust
    /// (ADR 0170). Its `` !`command` `` lines ask the gate by themselves on
    /// Claude Code (ADR 0309).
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
        /// The path a move takes it from (Codex's `moved_from`).
        from: Option<&'a str>,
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
    /// Asks the user: `AskUserQuestion` (Codex's `requestUserInput` comes
    /// as it).
    Question,
    /// `ExitPlanMode`, with the plan its input carries.
    PlanExit {
        /// The plan.
        plan: Option<&'a str>,
        /// Its title, when the input names one.
        title: Option<&'a str>,
    },
    /// `EnterPlanMode`.
    PlanEnter,
    /// One of Ensemblr's control tools: `mcp__ensemblr__ensemblr_*`, or
    /// Pi's `ensemblr_<op>` for an op the control layer serves.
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

/// The input keys a write names its file under: Claude Code's, Codex's
/// and Pi's as their drivers report them, then a notebook's.
const PATH_KEYS: [&str; 3] = ["file_path", "notebook_path", "path"];

/// The kind of `tool` called with `input`. `ensemblr_*` without the MCP
/// prefix is a control tool only to a caller that spells them so (Pi):
/// [`crate::gate`] checks that.
#[must_use]
pub fn kind<'a>(tool: &'a str, input: &'a Value) -> ToolKind<'a> {
    let text = |key: &str| input.get(key).and_then(Value::as_str);
    match tool {
        "Read"
        | "Grep"
        | "Glob"
        | "LS"
        | "NotebookRead"
        | "LSP"
        | "ToolSearch"
        | "TaskOutput"
        | "BashOutput"
        | "ListMcpResourcesTool"
        | "ReadMcpResourceTool" => ToolKind::Read,
        "WebFetch" | "WebSearch" => ToolKind::Web,
        "TodoWrite" | "TodoRead" | "TaskCreate" | "TaskUpdate" | "TaskList" | "TaskGet" => {
            ToolKind::OwnTasks
        }
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => ToolKind::Write {
            path: PATH_KEYS.iter().find_map(|key| text(key)),
            from: text("moved_from"),
        },
        "Bash" | "Monitor" => ToolKind::Shell {
            command: text("command"),
        },
        "KillShell" | "TaskStop" => ToolKind::StopShell,
        "EnterWorktree" | "ExitWorktree" => ToolKind::Worktree,
        "Agent" | "Task" => ToolKind::SubAgent,
        "AskUserQuestion" => ToolKind::Question,
        "ExitPlanMode" => ToolKind::PlanExit {
            plan: text("plan"),
            title: text("title"),
        },
        "EnterPlanMode" => ToolKind::PlanEnter,
        _ if control(tool) || bare_control(tool) => ToolKind::Control,
        _ if mcp(tool) => ToolKind::Mcp { name: tool },
        _ => ToolKind::Unknown { name: tool },
    }
}

/// What one of context-mode's tools runs, as the gate judges it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Code<'a> {
    /// Shell command lines, each run with `sh -c` in the worktree.
    Shell(Vec<&'a str>),
    /// Code in another language, or input that doesn't read.
    Other,
}

/// The context-mode tools that run code: `ctx_execute` with its
/// `language` and `code`, `ctx_batch` with its shell `commands`.
const RUNS_CODE: [&str; 2] = ["ctx_execute", "ctx_batch"];

/// What `name`, called with `input`, runs, when it is one of context-mode's
/// tools that run code (a server whose name holds `context-mode`, its tool
/// `ctx_execute` or `ctx_batch`); `None` for any other tool. [`kind`] sorts
/// it with every other MCP tool; the gate reads its shell code beside a shell
/// tool's own command, for the Harness rule, AFK's list and the compute queue.
pub(crate) fn runs_code<'a>(name: &str, input: &'a Value) -> Option<Code<'a>> {
    let (server, tool) = name.strip_prefix("mcp__")?.rsplit_once("__")?;
    if !server.contains("context-mode") || !RUNS_CODE.contains(&tool) {
        return None;
    }
    let shell = if tool == "ctx_batch" {
        input
            .get("commands")
            .and_then(Value::as_array)
            .and_then(|commands| commands.iter().map(Value::as_str).collect())
    } else {
        let language = input.get("language").and_then(Value::as_str);
        let code = input.get("code").and_then(Value::as_str);
        code.filter(|_| language == Some("shell"))
            .map(|code| vec![code])
    };
    Some(shell.map_or(Code::Other, Code::Shell))
}

/// `mcp__ensemblr__ensemblr_<op>`.
pub(crate) fn control(tool: &str) -> bool {
    tool.strip_prefix("mcp__ensemblr__ensemblr_")
        .is_some_and(|op| !op.is_empty())
}

/// `ensemblr_<op>`, as Pi holds them, for an op the control layer serves:
/// a Pi extension may name its own tool `ensemblr_sync`.
pub(crate) fn bare_control(tool: &str) -> bool {
    tool.strip_prefix("ensemblr_")
        .is_some_and(crate::control::placed_tool)
}

/// `mcp__<server>__<tool>`, both parts named.
fn mcp(tool: &str) -> bool {
    tool.strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
        .is_some_and(|(server, tool)| !server.is_empty() && !tool.is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Code, ToolKind, kind, runs_code};

    #[test]
    fn context_modes_code_reads_as_shell_lines_or_another_language() {
        let execute = "mcp__plugin_context-mode_context-mode__ctx_execute";
        let batch = "mcp__plugin_context-mode_context-mode__ctx_batch";
        let shell = json!({"language": "shell", "code": "git log -5"});
        let python = json!({"language": "python", "code": "print(1)"});
        let commands = json!({"commands": ["ls", "git status"], "queries": ["x"]});

        assert_eq!(
            runs_code(execute, &shell),
            Some(Code::Shell(vec!["git log -5"]))
        );
        assert_eq!(runs_code(execute, &python), Some(Code::Other));
        assert_eq!(
            runs_code(batch, &commands),
            Some(Code::Shell(vec!["ls", "git status"]))
        );
        assert_eq!(
            runs_code(batch, &json!({"commands": [1]})),
            Some(Code::Other)
        );
        assert_eq!(runs_code("mcp__other__ctx_execute", &shell), None);
        assert_eq!(
            runs_code("mcp__plugin_context-mode_context-mode__ctx_search", &shell),
            None
        );
    }

    #[test]
    fn tools_sort_by_the_names_the_drivers_report() {
        let input = json!({"file_path": "src/a.rs", "command": "ls", "plan": "# P"});
        assert_eq!(kind("Grep", &input), ToolKind::Read);
        assert_eq!(
            kind("MultiEdit", &input),
            ToolKind::Write {
                path: Some("src/a.rs"),
                from: None
            }
        );
        assert_eq!(
            kind("Bash", &input),
            ToolKind::Shell {
                command: Some("ls")
            }
        );
        assert_eq!(
            kind("mcp__ensemblr__ensemblr_run_queued", &input),
            ToolKind::Control
        );
        assert_eq!(
            kind("mcp__github__get_pr", &input),
            ToolKind::Mcp {
                name: "mcp__github__get_pr"
            }
        );
        assert_eq!(
            kind("mcp__ensemblr__", &input),
            ToolKind::Unknown {
                name: "mcp__ensemblr__"
            }
        );
        assert_eq!(
            kind("Workflow", &input),
            ToolKind::Unknown { name: "Workflow" }
        );
    }
}
