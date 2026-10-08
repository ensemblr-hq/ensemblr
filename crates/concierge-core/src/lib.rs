//! Concierge's domain model, named after `GLOSSARY.md`.
//!
//! Plain types and the rules between them. Nothing here does I/O, spawns a
//! process or knows which platform it runs on; the daemon and the UIs build
//! on these types instead of defining their own.

mod access;

pub use access::{AccessLevel, Grant};
