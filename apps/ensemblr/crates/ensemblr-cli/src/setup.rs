//! `ensemblr setup`, `ensemblr diagnostics` and `ensemblr open-in`
//! (phase 15, Builder B).

use ensemblr_client::Client;

use crate::CliError;
use crate::refs::WorkspaceRef;

/// Prints the setup checks, after running them again with `recheck`.
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder B writes the command"
)]
pub(crate) async fn setup(client: &Client, recheck: bool, json: bool) -> Result<(), CliError> {
    let _ = (client, recheck, json);
    unimplemented!("phase 15, Builder B")
}

/// Prints the diagnostics bundle, or with `save` where it was saved.
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder B writes the command"
)]
pub(crate) async fn diagnostics(client: &Client, save: bool) -> Result<(), CliError> {
    let _ = (client, save);
    unimplemented!("phase 15, Builder B")
}

/// Opens `workspace` in `target`, or lists the targets.
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder B writes the command"
)]
pub(crate) async fn open_in(
    client: &Client,
    workspace: &WorkspaceRef,
    target: Option<String>,
) -> Result<(), CliError> {
    let _ = (client, workspace, target);
    unimplemented!("phase 15, Builder B")
}
