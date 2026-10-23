//! The mechanics of a replicated event log, shared by every app built on
//! it (ADR 0102): the hybrid logical clock that orders events ([`Hlc`]),
//! read from a [`Clock`], and the hashes and references of the blobs
//! events name ([`BlobHash`], [`BlobRef`]).
//!
//! Each app keeps its own events and their JSON. This crate does no I/O
//! and knows no app's events.

mod blob;
mod hlc;

pub use blob::{BlobHash, BlobHasher, BlobRef, BlobSeal, InvalidBlobHash};
pub use hlc::{Clock, Hlc, SystemClock};
