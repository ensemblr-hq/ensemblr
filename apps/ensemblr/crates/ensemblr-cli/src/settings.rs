//! Phase 15's commands (TSC-327): `ensemblr config get|set|path` (Builder
//! A, `config.rs`), `ensemblr setup [--recheck]`, `ensemblr diagnostics
//! [--save]` and `ensemblr open-in <workspace> [target]` (Builder B,
//! `setup.rs`). The CLI can do anything the app can (ADR 0105); each prints
//! the codes' English fallbacks (ADR 0115).

use clap::Subcommand;
use ensemblr_client::Client;

use crate::config::ConfigCommand;
use crate::refs::WorkspaceRef;
use crate::{CliError, config, setup};

/// Phase 15's commands, flattened into the CLI's own.
#[derive(Debug, Subcommand)]
pub(crate) enum SettingsCommand {
    /// `config.json`: a setting's value and where it comes from, a change
    /// through the daemon's one writer, or where the file is.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// The setup checks, and whether Ensemblr is ready.
    Setup {
        /// Run them again first.
        #[arg(long)]
        recheck: bool,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// The diagnostics bundle, redacted, for a bug report.
    Diagnostics {
        /// Say where it was saved instead of printing it.
        #[arg(long)]
        save: bool,
    },
    /// Open a Workspace's folder in an editor, a terminal or a file
    /// manager; with no target, list them.
    OpenIn {
        /// Its name, its id, or the start of its id.
        workspace: WorkspaceRef,
        /// The target's id, or none to list them.
        target: Option<String>,
    },
}

/// Runs `command` against the daemon.
pub(crate) async fn run(client: &Client, command: SettingsCommand) -> Result<(), CliError> {
    match command {
        SettingsCommand::Config { command } => config::config(client, command).await,
        SettingsCommand::Setup { recheck, json } => setup::setup(client, recheck, json).await,
        SettingsCommand::Diagnostics { save } => setup::diagnostics(client, save).await,
        SettingsCommand::OpenIn { workspace, target } => {
            setup::open_in(client, &workspace, target).await
        }
    }
}
