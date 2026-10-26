//! Builder C (phase 16): Collaborators on a Workspace (Concierge ADR 0086,
//! 0098). The owner invites an Account that exists on the same server by
//! email, sealing every key epoch to it, and removes one with a new epoch.
//! A Collaborator's Machines run their own turns with their own Harness
//! logins, start in Approval required and share the Workspace lease.

#![expect(
    clippy::unused_async,
    reason = "step 0's stubs; each awaits once its Builder writes it"
)]

use std::sync::Arc;

use ensemblr_core::{AccountId, EmailAddress, WorkspaceId};
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// `Sync(Workspace)` once the Account at `email` is invited.
pub(crate) async fn invite(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _email: EmailAddress,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}

/// `Sync(Workspace)` once `account` is removed.
pub(crate) async fn remove(
    _shared: &Arc<Shared>,
    _workspace: WorkspaceId,
    _account: AccountId,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}
