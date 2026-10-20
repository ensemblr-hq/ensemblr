//! Sorting a tool call into the [`Action`] approval decides on.
//!
//! A shell command is read for the deletes it runs (the `shell` module):
//! a deleting program counts only where the shell runs it, and a delete of
//! nothing but the Task's own Scratch removes Claude's own files, so it
//! counts as a shell command (ADR 0084).
//!
//! Reading a command this way is a guess, not a limit. A command that
//! deletes through an interpreter, such as `python -c` or `perl -e`, isn't
//! caught; the sandbox is what really bounds a Task (ADR 0004).

mod lex;
mod paths;
mod shell;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use concierge_core::{AccessLevel, Action, ActionKind};
use serde_json::Value;

/// What approval knows of a Task when it sorts one of its tool calls.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Context<'a> {
    /// The Task's Scratch. A delete of nothing but what is inside it, its
    /// `.work` folder included, removes Claude's own files and counts as a
    /// shell command, not a permanent delete (ADR 0084).
    pub(crate) scratch: &'a Path,
    /// Where every shell command starts: the directory `claude` runs in.
    /// Claude Code goes back to it after each command.
    pub(crate) working_directory: &'a Path,
    /// The home directory, for a path that starts with `~`.
    pub(crate) home: &'a Path,
    /// What the user allowed to delete for the rest of the Task: deleting
    /// programs such as `rm` or `find -delete`, and MCP tools.
    pub(crate) allowed: &'a BTreeSet<String>,
}

/// A tool call as approval sorts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sorted {
    /// What the call does.
    pub(crate) kind: ActionKind,
    /// For a permanent delete, what deletes: the program, such as `rm`,
    /// `find -delete`, `git clean` or `rsync --delete`, or the MCP tool's
    /// name. "Allow for the rest of this Task" allows it by this name.
    pub(crate) deleter: Option<String>,
    /// For a permanent delete, the part of the call to quote in the
    /// prompt: the simple command that deletes, as Claude wrote it, or the
    /// MCP tool's name.
    pub(crate) trigger: Option<String>,
}

impl Sorted {
    fn plain(kind: ActionKind) -> Self {
        Self {
            kind,
            deleter: None,
            trigger: None,
        }
    }

    fn delete(deleter: String, trigger: String) -> Self {
        Self {
            kind: ActionKind::PermanentDelete,
            deleter: Some(deleter),
            trigger: Some(trigger),
        }
    }
}

/// What a call of `tool` with `input` does, for a Task in `context`.
///
/// A shell command is a permanent delete when one of the deletes it runs
/// touches something outside the Task's Scratch, or something not known
/// until it runs, and its deleter isn't one the user allowed for the rest
/// of the Task; the first such delete is the one a prompt names. An MCP
/// tool named for deleting is a permanent delete unless the user allowed
/// it. Anything else is sorted as [`kind_of`] sorts it.
pub(crate) fn sort(tool: &str, input: &Value, context: &Context<'_>) -> Sorted {
    if tool == "Bash" {
        let command = input.get("command").and_then(Value::as_str).unwrap_or("");
        let scratch = fs::canonicalize(context.scratch).ok();
        let inside = |target: &Option<paths::Target>| match (target, &scratch) {
            (Some(target), Some(scratch)) => paths::inside(target, scratch),
            _ => false,
        };
        let asks = shell::deletes(command, Some(context.working_directory), Some(context.home))
            .into_iter()
            .find(|delete| {
                !context.allowed.contains(&delete.deleter) && !delete.targets.iter().all(inside)
            });
        return match asks {
            Some(delete) => Sorted::delete(delete.deleter, delete.trigger),
            None => Sorted::plain(ActionKind::ShellCommand),
        };
    }
    match kind_of(tool, input) {
        ActionKind::PermanentDelete if context.allowed.contains(tool) => {
            Sorted::plain(ActionKind::OutboundAction)
        }
        ActionKind::PermanentDelete => Sorted::delete(tool.to_owned(), tool.to_owned()),
        kind => Sorted::plain(kind),
    }
}

/// Words in an MCP tool's name that say it deletes something.
const DELETING_WORDS: [&str; 9] = [
    "delete", "destroy", "purge", "erase", "wipe", "remove", "drop", "unlink", "truncate",
];

/// The action a call of `tool`, sorted as `kind`, is for a Task at
/// `level`.
///
/// Below Full access the sandbox bounds whatever a call does (ADR 0004):
/// a file outside the level isn't there, and the network goes through the
/// level's proxy. So a call counts as inside the level, except a shell
/// command at Sandboxed, which has no shell, a Bash call that deletes
/// included. Claude Code's own rules deny Bash there; one that gets past
/// them asks in Ask and Auto, and Never ask refuses it.
pub(crate) fn action(tool: &str, kind: ActionKind, level: AccessLevel) -> Action {
    let shell = matches!(kind, ActionKind::ShellCommand) || tool == "Bash";
    if level == AccessLevel::Sandboxed && shell {
        Action::outside(kind)
    } else {
        Action::inside(kind)
    }
}

/// What a call of `tool` with `input` does, wherever it runs.
///
/// Claude Code's own tools are sorted by what they do. Anything else, an
/// MCP tool or a tool this list doesn't know yet, counts as an outbound
/// action, so Ask mode asks about it. A shell command that runs a delete,
/// or an MCP tool named for deleting, counts as a permanent delete; a false
/// alarm only costs a question. [`sort`] narrows that down for a Task.
pub(crate) fn kind_of(tool: &str, input: &Value) -> ActionKind {
    match tool {
        // Reading files and the web, planning and delegating change nothing
        // by themselves; a subagent's own tool calls are asked about
        // separately.
        "Read" | "Glob" | "Grep" | "LS" | "NotebookRead" | "WebFetch" | "WebSearch"
        | "TodoWrite" | "Task" | "Agent" | "ExitPlanMode" => ActionKind::Read,
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => ActionKind::Write,
        "Bash" => {
            let command = input.get("command").and_then(Value::as_str).unwrap_or("");
            if shell::deletes(command, None, None).is_empty() {
                ActionKind::ShellCommand
            } else {
                ActionKind::PermanentDelete
            }
        }
        "BashOutput" | "KillBash" | "KillShell" => ActionKind::ShellCommand,
        mcp if mcp.starts_with("mcp__") && sounds_deleting(mcp) => ActionKind::PermanentDelete,
        _ => ActionKind::OutboundAction,
    }
}

fn sounds_deleting(tool: &str) -> bool {
    let tool = tool.to_lowercase();
    DELETING_WORDS.iter().any(|word| tool.contains(word))
}
