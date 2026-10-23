//! The one client the Ensemblr app and the `ensemblr` CLI talk to the
//! daemon through (ADR 0105; Concierge ADR 0003). Nothing else speaks
//! `ensemblr-protocol`.
//!
//! When there is no socket, `connect_or_start` starts the daemon
//! itself, detached, with this process's `ENSEMBLR_NEXT_*` variables and no
//! other `ENSEMBLR_*` one, and connects once it answers (phase 4, Builder
//! B).

pub use ensemblr_protocol::places;
