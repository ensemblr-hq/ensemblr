//! The daemon's own SQLite database (ADR 0007).
//!
//! Every stream-json event of every Task lands here, with full-text search.
//! The UIs read history, scrollback and search results from this store and
//! never from Claude Code's transcript files. The same append-only log is
//! what paired Machines replicate (ADR 0009).
