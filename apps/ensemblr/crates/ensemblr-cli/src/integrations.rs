//! Phase 14's commands (TSC-326), flattened into the CLI's own, each
//! part's in its own file: `ensemblr linear` (Builder B), `ensemblr
//! infisical` and `ensemblr secrets` (Builder A), `ensemblr issues`
//! (Builder C). The CLI can do anything the app can (ADR 0105); each
//! prints the codes' English fallbacks (ADR 0115). A secret's value is
//! read from stdin, never from the command line.

mod infisical;
mod issues;
mod kaneo;
mod linear;
mod secrets;

use crate::{CliError, Target};
use clap::Subcommand;

/// Phase 14's commands.
#[derive(Debug, Subcommand)]
pub(crate) enum IntegrationsCommand {
    /// Linear accounts and Linear's Work on issue script.
    Linear {
        #[command(subcommand)]
        command: linear::LinearCommand,
    },
    /// Kaneo accounts connected with API keys.
    Kaneo {
        #[command(subcommand)]
        command: kaneo::KaneoCommand,
    },
    /// Infisical Machine Identities: add, check, remove, list projects.
    Infisical {
        #[command(subcommand)]
        command: infisical::InfisicalCommand,
    },
    /// Secret rows: set (the value from stdin), remove, list.
    Secrets {
        #[command(subcommand)]
        command: secrets::SecretsCommand,
    },
    /// The Backlog's Tracker issues.
    Issues(issues::IssuesArgs),
}

/// Runs `command` against the daemon at `target`, returning its output status.
/// # Errors
/// Returns input, connection, daemon or output failures.
pub(crate) async fn run(target: &Target, command: IntegrationsCommand) -> Result<(), CliError> {
    match command {
        IntegrationsCommand::Kaneo { command } => kaneo::run(target, command).await,
        IntegrationsCommand::Linear { command } => linear::run(target, command).await,
        IntegrationsCommand::Infisical { command } => {
            infisical::run(&target.connect().await?, command).await
        }
        IntegrationsCommand::Secrets { command } => {
            secrets::run(&target.connect().await?, command).await
        }
        IntegrationsCommand::Issues(args) => issues::run(&target.connect().await?, args).await,
    }
}
