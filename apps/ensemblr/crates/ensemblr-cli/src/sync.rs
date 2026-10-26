//! Phase 16's commands (TSC-328), flattened into the CLI's own (Builder
//! C): `ensemblr sync status|sign-in|sign-out|now`, `ensemblr move-here`
//! and `ensemblr keep-it-there`. The CLI can do anything the app can (ADR
//! 0105); each prints the codes' English fallbacks (ADR 0115).

use clap::Subcommand;
use ensemblr_client::Client;

use crate::CliError;
use crate::refs::WorkspaceRef;

/// Phase 16's commands.
#[derive(Debug, Subcommand)]
pub(crate) enum SyncCommand {
    /// This Machine's Account and its sync.
    Sync {
        #[command(subcommand)]
        command: AccountCommand,
    },
    /// Ask the Machine that holds a Workspace for its lease.
    MoveHere {
        /// The Workspace: its id, or the start of its id.
        workspace: WorkspaceRef,
        /// Stop the holder's turns and run scripts first.
        #[arg(long)]
        stop: bool,
    },
    /// Stop asking for a Workspace's lease, and drop the messages that
    /// waited for it.
    KeepItThere {
        /// The Workspace.
        workspace: WorkspaceRef,
    },
}

/// `ensemblr sync`'s commands.
#[derive(Debug, Subcommand)]
pub(crate) enum AccountCommand {
    /// Where sync stands, the Account and its Machines.
    Status {
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Sign this Machine in: a code is mailed, then asked for, and an
    /// existing Account's Recovery key.
    SignIn {
        /// The Sync server's address, `https://…`.
        server: String,
        /// The Account's email address.
        email: String,
    },
    /// Sign this Machine out.
    SignOut {
        /// Sign out even though changes haven't reached the server.
        #[arg(long)]
        this_machine_only: bool,
    },
    /// Run a sync round now.
    Now,
}

/// Runs `command`.
#[expect(clippy::unimplemented, reason = "Builder C writes the commands")]
pub(crate) async fn run(_client: &Client, _command: SyncCommand) -> Result<(), CliError> {
    unimplemented!("phase 16's commands")
}
