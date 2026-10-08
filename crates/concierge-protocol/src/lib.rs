//! The wire protocol between the daemon and its clients over the local
//! socket (ADR 0003).
//!
//! Internal: only `concierge-daemon` and `concierge-client` depend on this
//! crate. A UI never speaks the protocol itself; it goes through
//! `concierge-client`, so the protocol has one implementation per side.
