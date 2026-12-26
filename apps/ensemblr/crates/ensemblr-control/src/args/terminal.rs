//! The arguments of the terminal ops (Builder A): the setup and run
//! scripts, shells, the compute queue and redaction. Field
//! names and required flags are frozen by the conformance test; the doc
//! comments are what the model reads, and [`Args::check`]'s rules are A's.

use schemars::JsonSchema;
use serde::Deserialize;

use super::invalid;
use crate::envelope::Envelope;

/// What `start_terminal` starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StartKind {
    /// The setup script.
    Setup,
    /// A run script.
    Run,
    /// A shell.
    Spawn,
}

/// A script terminal, named by its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScriptKind {
    /// The setup script.
    Setup,
    /// The run script.
    Run,
}

/// `ensemblr_start_terminal`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StartTerminal {
    /// `setup`, `run` or `spawn` (a shell).
    pub kind: StartKind,
    /// Which run script, from `list_run_scripts` (with `run` only).
    pub script_name: Option<String>,
    /// Stop the one already running and start it again (with `setup` or
    /// `run` only).
    pub restart: Option<bool>,
    /// The Workspace to act in. The Concierge, which has none of its own,
    /// names one; every other caller acts in its own and leaves it out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_list_run_scripts`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ListRunScripts {
    /// The Workspace to act in. The Concierge, which has none of its own,
    /// names one; every other caller acts in its own and leaves it out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_stop_terminal`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StopTerminal {
    /// The terminal; or name it by `kind`, not both.
    pub terminal_id: Option<String>,
    /// `setup` or `run`; or name it by `terminalId`, not both.
    pub kind: Option<ScriptKind>,
    /// Also close its dock tab.
    pub close: Option<bool>,
    /// The Workspace to act in. The Concierge, which has none of its own,
    /// names one; every other caller acts in its own and leaves it out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_write_terminal`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WriteTerminal {
    /// The terminal.
    pub terminal_id: String,
    /// What to type; end a line with `\n` to submit it.
    pub input: String,
}

/// `ensemblr_read_terminal_output`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReadTerminalOutput {
    /// The terminal; or name it by `kind`, not both.
    pub terminal_id: Option<String>,
    /// `setup` or `run`; or name it by `terminalId`, not both.
    pub kind: Option<ScriptKind>,
    /// Keep the escape codes.
    pub ansi: Option<bool>,
}

/// `ensemblr_run_queued`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RunQueued {
    /// The heavy command: a build, a test suite, a typecheck.
    pub command: String,
    /// Where it runs, relative to the Workspace's root.
    pub cwd: Option<String>,
    /// What the queue shows it as.
    pub label: Option<String>,
    /// Wait for it (the default); `false` queues it and answers at once.
    pub wait: Option<bool>,
    /// How long to wait, at most 300000.
    pub timeout_ms: Option<u64>,
}

/// `ensemblr_wait_for_job`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WaitForJob {
    /// The jobs; every unfinished job of yours when left out.
    pub job_ids: Option<Vec<String>>,
    /// How long to wait, at most 300000.
    pub timeout_ms: Option<u64>,
}

/// `ensemblr_cancel_job`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CancelJob {
    /// The job.
    pub job_id: String,
}

/// `ensemblr_list_terminals`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ListTerminals {
    /// Another Workspace's terminals; your own when left out.
    pub workspace_id: Option<String>,
}

/// `redactText` (`/invoke` only).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RedactText {
    /// The text, at most 500000 characters.
    pub text: String,
}

/// The terminal ops' arguments, a variant per op, each its op's struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    StartTerminal(StartTerminal),
    ListRunScripts(ListRunScripts),
    StopTerminal(StopTerminal),
    WriteTerminal(WriteTerminal),
    ReadTerminalOutput(ReadTerminalOutput),
    RunQueued(RunQueued),
    WaitForJob(WaitForJob),
    CancelJob(CancelJob),
    ListTerminals(ListTerminals),
    RedactText(RedactText),
}

/// The longest text `redactText` takes, in characters.
pub const MAX_REDACT_CHARS: usize = 500_000;

impl Args {
    /// The rules the schema can't say: exactly one way to name a terminal, `scriptName` only with
    /// `run`, `restart` only with `setup` or `run`, something to type or
    /// run, `cwd` relative and inside the worktree, the text's length.
    ///
    /// # Errors
    ///
    /// `invalid-args` naming the rule.
    pub fn check(&self) -> Result<(), Envelope> {
        match self {
            Self::StartTerminal(args) => start(args),
            Self::StopTerminal(args) => one_terminal(args.terminal_id.as_deref(), args.kind),
            Self::ReadTerminalOutput(args) => one_terminal(args.terminal_id.as_deref(), args.kind),
            Self::WriteTerminal(args) if args.input.is_empty() => {
                Err(invalid("`input` is empty: pass what to type."))
            }
            Self::RunQueued(args) => {
                if args.command.trim().is_empty() {
                    return Err(invalid("`command` is empty: pass the command to queue."));
                }
                args.cwd
                    .as_deref()
                    .map_or(Ok(()), super::workspace_relative)
            }
            Self::RedactText(args) if args.text.chars().count() > MAX_REDACT_CHARS => Err(invalid(
                format!("`text` is longer than {MAX_REDACT_CHARS} characters: redact it in parts."),
            )),
            _ => Ok(()),
        }
    }
}

/// The rule that names one terminal: exactly one of `terminal_id` and `kind`.
///
/// # Errors
///
/// `invalid-args` when both or neither are given.
pub(super) fn one_terminal(
    terminal_id: Option<&str>,
    kind: Option<ScriptKind>,
) -> Result<(), Envelope> {
    if terminal_id.is_some() == kind.is_some() {
        return Err(invalid(
            "Name the terminal by exactly one of `terminalId` or `kind`.",
        ));
    }
    Ok(())
}

/// `start_terminal`'s rules: a script's name only for `run`, a restart
/// only for a script.
fn start(args: &StartTerminal) -> Result<(), Envelope> {
    if args.script_name.is_some() && args.kind != StartKind::Run {
        return Err(invalid("`scriptName` goes only with `kind: \"run\"`."));
    }
    if args.restart.is_some() && args.kind == StartKind::Spawn {
        return Err(invalid(
            "`restart` goes only with `kind: \"setup\"` or `\"run\"`.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::args::parse;
    use crate::envelope::Code;
    use crate::op::Op;

    fn refused(op: Op, args: serde_json::Value) -> bool {
        parse(op, args).is_err_and(|envelope| envelope.code == Code::InvalidArgs)
    }

    #[test]
    fn the_terminal_ops_refuse_what_the_schema_cant() {
        assert!(refused(
            Op::StartTerminal,
            json!({"kind": "setup", "scriptName": "dev"})
        ));
        assert!(refused(
            Op::StartTerminal,
            json!({"kind": "spawn", "restart": true})
        ));
        assert!(
            parse(
                Op::StartTerminal,
                json!({"kind": "run", "scriptName": "dev", "restart": true})
            )
            .is_ok()
        );
        assert!(refused(Op::StopTerminal, json!({})));
        assert!(refused(
            Op::ReadTerminalOutput,
            json!({"terminalId": "x", "kind": "run"})
        ));
        assert!(refused(
            Op::WriteTerminal,
            json!({"terminalId": "x", "input": ""})
        ));
        assert!(refused(Op::RunQueued, json!({"command": "  "})));
        assert!(refused(
            Op::RunQueued,
            json!({"command": "cargo test", "cwd": "../elsewhere"})
        ));
        assert!(
            parse(
                Op::RunQueued,
                json!({"command": "cargo test", "cwd": "crates/a"})
            )
            .is_ok()
        );
        assert!(refused(
            Op::RedactText,
            json!({"text": "x".repeat(super::MAX_REDACT_CHARS + 1)})
        ));
    }
}
