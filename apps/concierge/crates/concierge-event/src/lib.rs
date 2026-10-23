//! The events of the replicated log, shared by the daemon's store and the
//! Sync server (ADR 0011).
//!
//! An [`Event`] says what happened to a Project, a Task, an Automation or a Skill.
//! Each one is identified by the Machine that wrote it and a per-Machine
//! sequence number ([`EventId`]) and stamped with a hybrid logical clock
//! ([`Hlc`]), which a Machine reads from a [`Clock`].
//!
//! [`codec`] is how an event is written down as JSON. The log outlives any
//! one version of Concierge and travels between Machines, so that format is
//! spelled out there instead of following the domain types. [`encode_event`]
//! and [`decode_event`] cover what most callers need; the store also folds
//! the stored types of [`codec`] into its projections.
//!
//! This crate does no I/O and knows nothing of SQLite, so the server can
//! read events without the daemon's store.

mod blob;
#[expect(
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::return_self_not_must_use,
    reason = "the stored types are the wire format's own conversions, public for the store's \
              projections; `encode_event` and `decode_event` are the documented entry points"
)]
pub mod codec;
mod event;
mod hlc;

// The fixture list's own paths name this crate, as its tests do.
#[cfg(test)]
extern crate self as concierge_event;
#[cfg(test)]
#[path = "../tests/support/every_variant.rs"]
mod every_variant;

pub use blob::{BlobHash, BlobHasher, BlobRef, BlobSeal, InvalidBlobHash};
pub use codec::{
    BARE_TOMBSTONE, Corrupt, decode_event, encode_event, is_tombstone, tombstone, tombstone_of,
    tombstoned,
};
pub use event::{
    AnsweredQuestion, Author, AutomationEvent, Event, EventId, FileContent, FilesEvent,
    NoticeRemedy, PermissionOutcome, ProjectEvent, ProjectFile, ProjectFileRoot, Recorded,
    Replicated, ScratchFile, SkillEvent, TaskActivity, TaskEvent,
};
pub use hlc::{Clock, Hlc, SystemClock};
