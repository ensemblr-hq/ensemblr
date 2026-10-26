//! `ensemblr mode|plan|queue` (phase 11, Builder B).
#![expect(
    clippy::unused_async,
    reason = "phase 11 step 0: Builder B writes these; delete this with the stubs"
)]

use ensemblr_client::Client;

use super::{ModeWord, PlanCommand, QueueCommand};
use crate::CliError;
use crate::refs::SessionRef;

/// `ensemblr mode <session> plan|afk|off`.
pub(super) async fn mode(
    client: &Client,
    session: &SessionRef,
    mode: ModeWord,
) -> Result<(), CliError> {
    let _ = (client, session, mode);
    Err(not_yet())
}

/// `ensemblr plan show|approve|refine|handoff <session>`.
pub(super) async fn plan(client: &Client, command: PlanCommand) -> Result<(), CliError> {
    let _ = (client, command);
    Err(not_yet())
}

/// `ensemblr queue list|cancel|start-now`.
pub(super) async fn queue(client: &Client, command: QueueCommand) -> Result<(), CliError> {
    let _ = (client, command);
    Err(not_yet())
}

fn not_yet() -> CliError {
    CliError::Usage("this command arrives with phase 11's Builder B".to_owned())
}
