//! Builder A: this Machine's Account (ADR 0065, 0070, 0098). Signing in
//! with the mailed code, a new Account's keys and its Recovery key shown
//! once, an existing Account opened with its Recovery key, the Account
//! file (`account.json` in the data dir, 0600, never in the store), and
//! signing out. One Account per Ensemblr database (Q9).

#![expect(
    clippy::unused_async,
    reason = "step 0's stubs; each awaits once its Builder writes it"
)]

use std::sync::Arc;

use ensemblr_core::EmailAddress;
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// `Sync(CodeSent)` once `server` mailed a code to `email`.
pub(super) async fn request_code(
    _shared: &Arc<Shared>,
    _server: String,
    _email: EmailAddress,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}

/// `Sync(SignedIn)` once this Machine is signed in.
pub(super) async fn sign_in(
    _shared: &Arc<Shared>,
    _server: String,
    _email: EmailAddress,
    _code: String,
    _recovery_key: Option<String>,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}

/// `Sync(SignedOut)` once this Machine is signed out.
pub(super) async fn sign_out(
    _shared: &Arc<Shared>,
    _this_machine_only: bool,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}
