//! The domain types Concierge and Ensemblr share (ADR 0102), named after
//! `GLOSSARY.md`. Plain types: no I/O, no clock, no randomness, no platform
//! code.

mod access;
mod account;
mod connector;
mod harness;
mod host;
mod id;
mod model;
mod sign_in;
#[cfg(feature = "serde")]
mod text_serde;
mod thinking;

pub use access::{Access, AccessLevel, Grant, GrantNeedsHigherAccess, Grants};
pub use account::{EmailAddress, InvalidEmailAddress};
pub use connector::{CODEX_APP_PREFIX, ConnectorSetting};
pub use harness::{Harness, INSTRUCTIONS_FILE_NAME};
pub use host::{HostAdvice, HostPattern, InvalidHostPattern, SHARED_SERVICES};
pub use id::{AccountId, MachineId, ParseIdError, SessionId};
pub use model::{InvalidModel, MAX_MODEL_LENGTH, Model};
pub use sign_in::{InvalidSignInCode, SignInCode};
pub use thinking::ThinkingLevel;

/// What [`id!`] expands to, so the crate that calls it needs no `uuid` of
/// its own.
#[doc(hidden)]
pub mod __private {
    pub use uuid::Uuid;
}
