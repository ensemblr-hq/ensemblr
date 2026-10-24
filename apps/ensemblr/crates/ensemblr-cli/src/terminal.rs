//! `ensemblr terminal list|start|stop|snapshot` (phase 9): a Workspace's
//! terminals, from the shell. Phase 9, Builder B.

use clap::Subcommand;
use ensemblr_client::Client;
use ensemblr_core::terminal::TerminalId;

use crate::CliError;
use crate::refs::WorkspaceRef;

/// What to do with terminals.
#[derive(Debug, Subcommand)]
pub(crate) enum TerminalCommand {
    /// List a Workspace's terminals.
    List {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Start a terminal in a live Workspace: a Shell, the setup script, a
    /// run script (the default one without a name) or a Terminal agent.
    Start {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// A Shell.
        #[arg(long, conflicts_with_all = ["setup", "run", "agent"])]
        shell: bool,
        /// The setup script.
        #[arg(long, conflicts_with_all = ["run", "agent"])]
        setup: bool,
        /// A run script; the default without a name.
        #[arg(long, value_name = "NAME", num_args = 0..=1, default_missing_value = "")]
        run: Option<String>,
        /// Stop the run script that runs first.
        #[arg(long, requires = "run")]
        restart: bool,
        /// A Terminal agent: claude, codex or vibe.
        #[arg(long, value_name = "HARNESS")]
        agent: Option<String>,
        /// Print it as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Stop a terminal.
    Stop {
        /// The terminal's id.
        terminal: TerminalId,
        /// Take its tab away too.
        #[arg(long)]
        close: bool,
    },
    /// Print a terminal's last lines.
    Snapshot {
        /// The terminal's id.
        terminal: TerminalId,
        /// How many lines, from the end.
        #[arg(long, default_value_t = 100)]
        lines: u32,
        /// Keep the colours.
        #[arg(long)]
        ansi: bool,
    },
}

/// Runs `command`.
#[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
pub(crate) async fn terminal(client: &Client, command: TerminalCommand) -> Result<(), CliError> {
    let _ = (client, command);
    unimplemented!("phase 9, Builder B")
}
