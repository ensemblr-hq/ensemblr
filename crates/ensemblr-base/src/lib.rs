//! The domain types Concierge and Ensemblr share (ADR 0102), named after
//! `GLOSSARY.md`, what one build knows about itself ([`build`]), and the
//! terminal-escape filter both CLIs print through.
//! Plain types and pure functions: no I/O, no clock, no randomness, no
//! platform code.

mod access;
mod account;
pub mod appimage;
pub mod build;
mod capital;
mod claude_sign_in;
mod connector;
pub mod failure;
mod fence;
mod front_matter;
pub mod fuzzy;
mod harness;
pub mod harness_activity;
pub mod hex;
mod host;
mod id;
mod install;
mod link;
pub mod memory;
mod model;
mod path;
mod question;
mod same_name;
#[cfg(feature = "serde")]
pub mod serde_text;
mod sign_in;
mod size;
mod speech_model;
mod terminal_text;
#[cfg(feature = "serde")]
mod text_serde;
mod thinking;
pub mod update;

pub use access::{Access, AccessLevel, Grant, GrantNeedsHigherAccess, Grants};
pub use account::{EmailAddress, InvalidEmailAddress};
pub use capital::capitalised;
pub use claude_sign_in::ClaudeSignInFailure;
pub use connector::{CODEX_APP_PREFIX, ConnectorSetting};
pub use failure::{CancelledBy, FailureCause, Limit, TurnFailure};
pub use fence::fenced;
pub use front_matter::front_matter_value;
pub use harness::{Harness, INSTRUCTIONS_FILE_NAME};
pub use host::{HostAdvice, HostPattern, InvalidHostPattern, SHARED_SERVICES};
pub use id::{AccountId, MachineId, ParseIdError, SessionId};
pub use install::Install;
pub use link::trim_link;
pub use model::{InvalidModel, MAX_MODEL_LENGTH, Model};
pub use path::lexical;
pub use question::{RECOMMENDED, plain_label};
pub use same_name::same_name;
pub use sign_in::{InvalidSignInCode, SignInCode};
pub use size::readable_size;
pub use speech_model::SpeechModelId;
pub use terminal_text::{describe, error_chain, for_stdout, is_hidden, visible};
pub use thinking::ThinkingLevel;

/// What [`id!`] expands to, so the crate that calls it needs no `uuid` of
/// its own.
#[doc(hidden)]
pub mod __private {
    pub use uuid::Uuid;
}
