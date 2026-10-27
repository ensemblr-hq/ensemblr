//! [`Directory`] on the engine: the Account behind an email address, from
//! the server's `find_account` with this Machine's token, and whether a
//! Machine is one of this Account's, from the Machines the server last
//! listed.

use ensemblr_core::{EmailAddress, MachineId};
use ensemblr_crypto::PublicKey;
use ensemblr_sync::client::SyncError;
use ensemblr_sync::wire::ErrorKind;

use super::Engine;
use super::round::problem;
use crate::collaborators::{Directory, FoundAccount};
use crate::sync::port::SyncProblem;

impl Directory for Engine {
    fn signed_in(&self) -> bool {
        self.session().is_some()
    }

    async fn find_account(
        &self,
        email: &EmailAddress,
    ) -> Result<Option<FoundAccount>, SyncProblem> {
        let session = self.session().ok_or(SyncProblem::NotSignedIn)?;
        let info = match session.client.find_account(&session.token, email).await {
            Ok(info) => info,
            Err(SyncError::Refused(body)) if body.kind == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(problem(error)),
        };
        // An Account with no key for Collaborators can't be sealed to yet.
        let Some(public_key) = info.public_key else {
            return Ok(None);
        };
        let fingerprint = PublicKey::from_base64(&public_key)
            .map_err(|_| SyncProblem::Refused("the Account's key isn't a key".to_owned()))?
            .fingerprint();
        Ok(Some(FoundAccount {
            account: info.id,
            public_key,
            fingerprint,
        }))
    }

    fn owns(&self, machine: MachineId) -> bool {
        self.with(|inner| inner.machines.iter().any(|listed| listed.id == machine))
    }
}
