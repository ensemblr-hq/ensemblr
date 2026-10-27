//! End-to-end encryption of what a Machine sends a Sync server: events,
//! blobs, the Account key and Published copies (ADR 0098).
//!
//! Every cryptographic primitive Concierge uses is here, and nothing else
//! is: no I/O, no async, no storage. A caller keeps a few base64 strings
//! (the Account key, a Task key it was given) and hands this crate bytes.
//!
//! - One [`AccountKey`] per Account; the [`RecoveryKey`] a person writes down
//!   [`wrap`]s it for the server to keep, and [`unwrap`] gets it back on a
//!   new Machine.
//! - Everything below it is derived with HKDF-SHA256: [`task_key`],
//!   [`project_key`], [`account_events_key`], [`blob_key`], [`published_key`],
//!   [`scope_id`], the [`CollaboratorKeyPair`], and Ensemblr's
//!   [`subject_key`].
//! - [`EventKey`] seals events deterministically (AES-256-GCM-SIV, a nonce
//!   from the Machine and sequence number); [`BlobKey`] seals blobs
//!   deterministically; [`PublishedKey`] seals Published copies with
//!   AES-256-GCM for a browser to open.
//! - [`seal_task_key`] and [`open_task_key`] hand a Task key to a
//!   Collaborator with HPKE.
//!
//! Secret types wipe themselves when dropped, print no bytes in `Debug`, and
//! compare in constant time.

mod aead;
mod blob;
mod collaborator;
mod derive;
mod error;
mod event;
mod published;
mod recovery;
mod secret;

pub use blob::BlobKey;
pub use collaborator::{CollaboratorKeyPair, PublicKey, SealedKey, open_task_key, seal_task_key};
pub use derive::{
    account_events_key, blob_key, project_key, published_key, scope_id, subject_key, task_key,
};
pub use error::CryptoError;
pub use event::EventKey;
pub use published::PublishedKey;
pub use recovery::{RecoveryKey, WrappedKey, unwrap, wrap};
pub use secret::AccountKey;

#[cfg(test)]
mod test_util {
    use std::fmt::Write as _;

    /// Lowercase hex, for the known-answer tests.
    pub(crate) fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
    }
}
