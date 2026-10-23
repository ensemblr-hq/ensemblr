//! The domain types Concierge and Ensemblr share (ADR 0102), named after
//! `GLOSSARY.md`. Plain types: no I/O, no clock, no randomness, no platform
//! code.

mod access;
mod harness;
mod host;
mod id;
mod model;
mod thinking;

pub use access::{Access, AccessLevel, Grant, GrantNeedsHigherAccess, Grants};
pub use harness::Harness;
pub use host::{HostAdvice, HostPattern, InvalidHostPattern, SHARED_SERVICES};
pub use id::{
    AccountId, AutomationId, MachineId, ParseIdError, ProjectId, RunId, SessionId, TaskId,
};
pub use model::{InvalidModel, MAX_MODEL_LENGTH, Model};
pub use thinking::ThinkingLevel;
