//! `ensemblr checkpoint|link` (phase 11, Builder C).
#![expect(
    clippy::unused_async,
    reason = "phase 11 step 0: Builder C writes these; delete this with the stubs"
)]

use std::path::PathBuf;

use ensemblr_client::Client;

use super::CheckpointCommand;
use crate::CliError;
use crate::refs::SessionRef;

/// `ensemblr checkpoint list|restore`.
pub(super) async fn checkpoint(
    client: &Client,
    command: CheckpointCommand,
) -> Result<(), CliError> {
    let _ = (client, command);
    Err(not_yet())
}

/// `ensemblr link <session> [DIR…]`.
pub(super) async fn link(
    client: &Client,
    session: &SessionRef,
    dirs: Vec<PathBuf>,
) -> Result<(), CliError> {
    let _ = (client, session, dirs);
    Err(not_yet())
}

fn not_yet() -> CliError {
    CliError::Usage("this command arrives with phase 11's Builder C".to_owned())
}
