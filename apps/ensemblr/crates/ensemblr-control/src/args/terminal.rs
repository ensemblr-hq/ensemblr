//! The arguments of the terminal ops (Builder A): Terminal agents, the
//! setup and run scripts, shells, the compute queue and redaction. Field
//! names and required flags are frozen by the conformance test; the doc
//! comments are what the model reads, and [`Args::check`]'s rules are A's.

use schemars::JsonSchema;
use serde::Deserialize;

use super::invalid;
use crate::envelope::Envelope;

/// `ensemblr_launch_harness`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LaunchHarness {
    /// The Terminal agent to open: `claude`, `codex` or `vibe`.
    pub harness_id: String,
}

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
}

/// `ensemblr_list_run_scripts`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListRunScripts {}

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
    LaunchHarness(LaunchHarness),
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

impl Args {
    /// The rules the schema can't say (A completes them: `scriptName` only
    /// with `run`, `restart` only with `setup` or `run`, `cwd` relative and
    /// inside the worktree, the text's length).
    ///
    /// # Errors
    ///
    /// `invalid-args` naming the rule.
    pub fn check(&self) -> Result<(), Envelope> {
        let one = |id: &Option<String>, kind: &Option<ScriptKind>| match (id, kind) {
            (Some(_), None) | (None, Some(_)) => Ok(()),
            _ => Err(invalid(
                "Name the terminal by exactly one of `terminalId` or `kind`.",
            )),
        };
        match self {
            Self::StopTerminal(args) => one(&args.terminal_id, &args.kind),
            Self::ReadTerminalOutput(args) => one(&args.terminal_id, &args.kind),
            _ => Ok(()),
        }
    }
}
