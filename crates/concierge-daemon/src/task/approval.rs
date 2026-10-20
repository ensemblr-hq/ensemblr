//! Sorting a tool call into the [`Action`] approval decides on.

use std::collections::BTreeSet;
use std::path::Path;

use concierge_core::{AccessLevel, Action, ActionKind};
use serde_json::Value;

/// What approval knows of a Task when it sorts one of its tool calls.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Context<'a> {
    /// The Task's Scratch. A delete of nothing but what is inside it, its
    /// `.work` folder included, removes Claude's own files and counts as a
    /// shell command, not a permanent delete (ADR 0083).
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

/// What a call of `tool` with `input` does, for a Task in `context`.
///
/// A delete the user allowed for the rest of the Task, or one of nothing
/// but the Task's own Scratch, counts as what the call is besides: a shell
/// command, or an MCP tool's outbound action.
pub(crate) fn sort(tool: &str, input: &Value, context: &Context<'_>) -> Sorted {
    let kind = kind_of(tool, input);
    if kind != ActionKind::PermanentDelete {
        return Sorted {
            kind,
            deleter: None,
            trigger: None,
        };
    }
    let (deleter, trigger, otherwise) = if tool == "Bash" {
        let command = input.get("command").and_then(Value::as_str).unwrap_or("");
        (
            "rm".to_owned(),
            command.trim().to_owned(),
            ActionKind::ShellCommand,
        )
    } else {
        (tool.to_owned(), tool.to_owned(), ActionKind::OutboundAction)
    };
    if context.allowed.contains(&deleter) {
        return Sorted {
            kind: otherwise,
            deleter: None,
            trigger: None,
        };
    }
    Sorted {
        kind,
        deleter: Some(deleter),
        trigger: Some(trigger),
    }
}

/// Programs that delete what they're given for good.
const DELETERS: [&str; 6] = ["rm", "rmdir", "unlink", "shred", "srm", "wipe"];

/// Words in an MCP tool's name that say it deletes something.
const DELETING_WORDS: [&str; 9] = [
    "delete", "destroy", "purge", "erase", "wipe", "remove", "drop", "unlink", "truncate",
];

/// Characters that end a word of a shell command, besides whitespace.
/// Braces and commas split a brace list such as `{rm,ls}` into its words.
const WORD_BREAKS: &str = ";|&()<>`{},";

/// The action a call of `kind` is, for a Task at `level`.
///
/// Below Full access the sandbox bounds whatever a call does (ADR 0004):
/// a file outside the level isn't there, and the network goes through the
/// level's proxy. So a call counts as inside the level, except a shell
/// command at Sandboxed, which has no shell. Claude Code's own rules deny
/// Bash there; one that gets past them is asked about whatever the
/// Approval mode.
pub(crate) fn action(kind: ActionKind, level: AccessLevel) -> Action {
    let shell = matches!(kind, ActionKind::ShellCommand);
    if level == AccessLevel::Sandboxed && shell {
        Action::outside(kind)
    } else {
        Action::inside(kind)
    }
}

/// What a call of `tool` with `input` does.
///
/// Claude Code's own tools are sorted by what they do. Anything else, an
/// MCP tool or a tool this list doesn't know yet, counts as an outbound
/// action, so Ask mode asks about it. A shell command or an MCP tool that
/// looks like it deletes something counts as a permanent delete, which
/// every Approval mode asks about; a false alarm only costs a question.
///
/// Reading a command this way is a guess, not a limit. A command that
/// deletes through an interpreter, such as `python -c` or `perl -e`, isn't
/// caught; phase 6's sandbox is what really bounds a Task.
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
            if deletes(command) {
                ActionKind::PermanentDelete
            } else {
                ActionKind::ShellCommand
            }
        }
        "BashOutput" | "KillBash" | "KillShell" => ActionKind::ShellCommand,
        mcp if mcp.starts_with("mcp__") && sounds_deleting(mcp) => ActionKind::PermanentDelete,
        _ => ActionKind::OutboundAction,
    }
}

/// Whether a shell command looks like it deletes files: it runs a deleting
/// program anywhere, `find` with `-delete`, `git clean`, or `rsync` with a
/// `--delete` option.
fn deletes(command: &str) -> bool {
    let words: Vec<String> = command
        .split(|character: char| character.is_whitespace() || WORD_BREAKS.contains(character))
        .map(unquote)
        .filter(|word| !word.is_empty())
        .collect();
    let runs = |name: &str| words.iter().any(|word| program(word) == name);
    if words.iter().any(|word| DELETERS.contains(&program(word))) {
        return true;
    }
    if runs("find") && words.iter().any(|word| word == "-delete") {
        return true;
    }
    if runs("rsync") && words.iter().any(|word| word.starts_with("--delete")) {
        return true;
    }
    words
        .iter()
        .skip_while(|word| program(word) != "git")
        .any(|word| word == "clean")
}

/// A word as the shell reads it, roughly: without the backslashes and
/// quotes that hide a program's name, so `\rm`, `r''m` and `"r"m` read as
/// `rm`.
fn unquote(word: &str) -> String {
    word.chars()
        .filter(|character| !matches!(character, '\\' | '\'' | '"'))
        .collect()
}

/// The program a word names, without its directory.
fn program(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

fn sounds_deleting(tool: &str) -> bool {
    let tool = tool.to_lowercase();
    DELETING_WORDS.iter().any(|word| tool.contains(word))
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, ActionKind, ApprovalMode};
    use serde_json::{Value, json};

    use super::{action, kind_of};

    fn bash(command: &str) -> ActionKind {
        kind_of("Bash", &json!({ "command": command }))
    }

    #[test]
    fn claude_codes_tools_are_sorted_by_what_they_do() {
        assert_eq!(kind_of("Read", &Value::Null), ActionKind::Read);
        assert_eq!(kind_of("WebFetch", &Value::Null), ActionKind::Read);
        assert_eq!(kind_of("Edit", &Value::Null), ActionKind::Write);
        assert_eq!(bash("ls -la"), ActionKind::ShellCommand);
    }

    #[test]
    fn mcp_and_unknown_tools_count_as_outbound_actions() {
        assert_eq!(
            kind_of("mcp__gmail__send", &Value::Null),
            ActionKind::OutboundAction
        );
        assert_eq!(
            kind_of("SomethingNew", &Value::Null),
            ActionKind::OutboundAction
        );
    }

    #[test]
    fn a_shell_command_that_deletes_is_a_permanent_delete() {
        for command in [
            "rm -rf /tmp/x",
            "/bin/rm file",
            "cd /tmp && rm x",
            "ls; rmdir empty",
            "echo $(unlink a)",
            "sudo shred -u secret",
            "true|xargs srm",
            "'rm' quoted",
            "find . -name '*.o' -delete",
            "git clean -fdx",
            "git -C repo clean -n",
            "ls\nwipe disk",
            "\\rm file",
            "r''m file",
            "\"r\"m file",
            "{rm,-rf,/tmp/x}",
            "rsync -a --delete src/ dst/",
            "rsync -a --delete-after src/ dst/",
        ] {
            assert_eq!(bash(command), ActionKind::PermanentDelete, "{command}");
        }
    }

    #[test]
    fn a_shell_command_that_only_mentions_deleting_stays_a_shell_command() {
        for command in [
            "echo firm",
            "grep -r remove src",
            "find . -name '*.rs'",
            "git status",
            "./cleanup.sh",
            "rsync -a src/ dst/",
            "echo --delete",
            "echo {a,b}",
        ] {
            assert_eq!(bash(command), ActionKind::ShellCommand, "{command}");
        }
    }

    #[test]
    fn an_mcp_tool_named_for_deleting_is_a_permanent_delete() {
        for tool in [
            "mcp__drive__delete_file",
            "mcp__db__DestroyTable",
            "mcp__mail__purge",
            "mcp__disk__erase",
            "mcp__notes__wipe_all",
            "mcp__github__remove_label",
            "mcp__db__drop_table",
            "mcp__fs__unlink",
            "mcp__db__TruncateTable",
        ] {
            assert_eq!(
                kind_of(tool, &Value::Null),
                ActionKind::PermanentDelete,
                "{tool}"
            );
        }
    }

    #[test]
    fn auto_mode_still_asks_before_a_permanent_delete() {
        let delete = action(bash("rm -rf /tmp/x"), AccessLevel::FullAccess);

        assert!(ApprovalMode::Auto.asks_before(delete));
    }

    #[test]
    fn at_full_access_ask_asks_before_a_write_and_auto_does_not() {
        let write = action(ActionKind::Write, AccessLevel::FullAccess);

        assert!(ApprovalMode::Ask.asks_before(write));
        assert!(!ApprovalMode::Auto.asks_before(write));
        assert!(!ApprovalMode::Ask.asks_before(action(ActionKind::Read, AccessLevel::FullAccess)));
    }

    #[test]
    fn inside_the_sandbox_auto_goes_ahead_and_ask_asks_before_a_write() {
        for level in [AccessLevel::FolderAccess, AccessLevel::HomeAccess] {
            let write = action(ActionKind::Write, level);
            let shell = action(bash("ls"), level);

            assert!(!ApprovalMode::Auto.asks_before(write), "{level}");
            assert!(!ApprovalMode::Auto.asks_before(shell), "{level}");
            assert!(ApprovalMode::Ask.asks_before(write), "{level}");
        }
    }

    #[test]
    fn a_shell_command_at_sandboxed_is_asked_about_whatever_the_mode() {
        let shell = action(bash("ls"), AccessLevel::Sandboxed);

        assert!(ApprovalMode::Auto.asks_before(shell));
        assert!(!ApprovalMode::Auto.asks_before(action(ActionKind::Write, AccessLevel::Sandboxed)));
    }
}
