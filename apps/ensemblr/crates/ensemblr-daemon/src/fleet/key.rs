//! This Machine's key in the keyring, `fleet/machine-key` (ADR 0192, 0191).
//!
//! It goes through the daemon's one keyring, so a headless Machine uses the
//! file store its user accepted. The key is read only once the list has a
//! member: a Machine that never joined never asks the keyring anything.

use ensemblr_fleet::MachineSecret;
use ensemblr_protocol::{Failure, FleetFailure};
use ensemblr_secrets::{Key, Secret};

use crate::shared::Shared;

/// What a keyring browser shows the key as.
const LABEL: &str = "Ensemblr Fleet key";

fn key() -> Key {
    Key::new("fleet/machine-key")
}

/// How a keyring's refusal reads to whoever asked.
pub(super) fn refused(failure: &Failure) -> Failure {
    Failure::Fleet(FleetFailure::Keyring {
        reason: failure.to_string(),
    })
}

/// A secret that can't be read back as a key is as good as none: the caller
/// makes a new one, which is what joining again does.
fn unreadable(error: &impl std::fmt::Display) {
    tracing::warn!(%error, "the Fleet key in the keyring isn't a key; ignoring it");
}

/// The key the keyring holds, if any.
pub(super) async fn load(shared: &Shared) -> Result<Option<MachineSecret>, Failure> {
    let held = shared
        .integrations
        .keyring
        .get(&key())
        .await
        .map_err(|failure| refused(&failure))?;
    Ok(held.and_then(
        |secret| match MachineSecret::from_bytes(secret.as_bytes()) {
            Ok(secret) => Some(secret),
            Err(error) => {
                unreadable(&error);
                None
            }
        },
    ))
}

/// A new key, kept in the keyring in place of any other.
pub(super) async fn make(shared: &Shared) -> Result<MachineSecret, Failure> {
    let secret = MachineSecret::generate().map_err(|error| {
        tracing::error!(%error, "couldn't make a Fleet key");
        Failure::Internal
    })?;
    let bytes = secret.to_bytes();
    let value = Secret::from(bytes.to_vec());
    shared
        .integrations
        .keyring
        .set(&key(), LABEL, &value)
        .await
        .map_err(|failure| refused(&failure))?;
    Ok(secret)
}

/// Removes the key, then runs `commit`, which clears the list. When the
/// keyring refuses, `commit` doesn't run and the failure says why.
pub(super) async fn delete_and_commit(
    shared: &Shared,
    commit: impl FnOnce() -> Result<(), Failure>,
) -> Result<(), Failure> {
    shared
        .integrations
        .keyring
        .delete_and_commit(&key(), LABEL, commit)
        .await
}

/// The key as the keyring holds it, for the tests.
#[cfg(test)]
pub(crate) async fn held(shared: &Shared) -> Option<Secret> {
    shared.integrations.keyring.get(&key()).await.ok().flatten()
}

/// Puts `secret` in the keyring, as one that kept it over a restart would hold
/// it, and loads it as the upkeep does.
#[cfg(test)]
pub(crate) async fn restore(shared: &std::sync::Arc<Shared>, secret: &Secret) {
    shared
        .integrations
        .keyring
        .set(&key(), LABEL, secret)
        .await
        .unwrap();
    super::requests::retry(shared).await;
}
