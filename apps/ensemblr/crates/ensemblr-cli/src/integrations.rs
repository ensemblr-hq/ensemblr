//! Phase 14's commands (TSC-326), flattened into the CLI's own, each
//! part's in its own file: `ensemblr linear` (Builder B), `ensemblr
//! infisical` and `ensemblr secrets` (Builder A), `ensemblr issues`
//! (Builder C). The CLI can do anything the app can (ADR 0105); each
//! prints the codes' English fallbacks (ADR 0115). A secret's value is
//! read from stdin, never from the command line.

mod infisical;
mod issues;
mod linear;
mod secrets;

use clap::Subcommand;
use ensemblr_client::Client;

use crate::CliError;

/// Phase 14's commands.
#[derive(Debug, Subcommand)]
pub(crate) enum IntegrationsCommand {
    /// Linear accounts: connect, list, disconnect.
    Linear {
        #[command(subcommand)]
        command: linear::LinearCommand,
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

/// Runs `command` against the daemon.
pub(crate) async fn run(client: &Client, command: IntegrationsCommand) -> Result<(), CliError> {
    match command {
        IntegrationsCommand::Linear { command } => linear::run(client, command).await,
        IntegrationsCommand::Infisical { command } => infisical::run(client, command).await,
        IntegrationsCommand::Secrets { command } => secrets::run(client, command).await,
        IntegrationsCommand::Issues(args) => issues::run(client, args).await,
    }
}
