//! Builder B (phase 16): the file mechanics of Concierge's daemon, moved
//! from its `sync/files/disk.rs` and the stateless half of `transcript.rs`:
//! opening without following links, temporary files beside their target
//! (the caller names the prefix),
//! paths kept inside a folder, hashing, and a transcript's append-only
//! parts. Concierge's Task and store glue stays in its daemon.
//!
//! - [`below`]: files reached by handle from a directory an agent writes in,
//!   so a directory swapped for a link leads nowhere.
//! - [`disk`]: reading and writing a file the log names without leaving
//!   the folder it is for.
//! - [`parts`]: a Harness's transcript as append-only parts (Concierge ADR
//!   0074): what to send of it, and what to write back.
//! - [`case`]: names that differ only by case on a volume that can't hold
//!   both.

pub mod below;
pub mod case;
pub mod disk;
pub mod parts;
