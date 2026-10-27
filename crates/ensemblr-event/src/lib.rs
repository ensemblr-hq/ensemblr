//! The mechanics of a replicated event log, shared by every app built on
//! it (ADR 0102). Each app keeps its own events and their JSON; this crate
//! does no I/O and knows no app's events.
//!
//! - An event is identified by the Machine that wrote it and that
//!   Machine's own numbering ([`EventId`]), and stamped with a hybrid
//!   logical clock ([`Hlc`]) read from a [`Clock`].
//! - It is about at most one thing, a [`Subject`]: a kind each app names
//!   ([`SubjectKind`]) and an id.
//! - A log holds it as a [`Recorded`]: the envelope, with the payload as
//!   the JSON first written, `Recorded<String>`.
//! - An app's [`Codec`] reads and writes that JSON, and [`Payload`] keeps
//!   what this version can't read as it was (ADR 0011).
//! - Events name blobs by their hash ([`BlobHash`], [`BlobRef`]), which an
//!   app can write in its JSON as they are (Ensemblr does, phase 16).

mod blob;
mod blob_json;
mod codec;
mod envelope;
mod hlc;
mod id;
mod subject;

pub use blob::{BlobHash, BlobHasher, BlobRef, BlobSeal, InvalidBlobHash};
pub use codec::{Codec, Corrupt, Payload, from_json, to_json};
pub use envelope::Recorded;
pub use hlc::{Clock, Hlc, SystemClock};
pub use id::EventId;
pub use subject::{Subject, SubjectKind};
