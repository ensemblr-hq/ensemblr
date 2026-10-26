//! Concierge's events through the Sync server, which moved to the shared
//! side in phase 16 (`ensemblr-server`): what `master`'s client sends and
//! gets back, and Collaborators, both with events Concierge's daemon
//! encodes. The server reads only their envelopes (ADR 0098), so these
//! tests are the check that Concierge's bytes still work against it.

mod collaborators;
mod envelope;
mod main_client;
mod migration;
mod support;
