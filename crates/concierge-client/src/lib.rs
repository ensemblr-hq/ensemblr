//! The one client both UIs use to talk to the daemon (ADR 0003).
//!
//! The Linux UI links this crate directly. The Mac app reaches it through
//! `concierge-ffi`. Behaviour that is not presentation belongs in the daemon,
//! not here and not in a UI (ADR 0002).
