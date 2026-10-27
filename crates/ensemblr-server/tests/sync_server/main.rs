//! The Sync server, started in this process and asked over HTTP and its
//! push socket, and its CLI run against the same database.

mod account_deletion;
mod apps;
mod blobs;
mod cli;
mod copy_support;
mod envelope;
mod events;
mod machines;
mod migration;
mod old_clients;
mod opaque;
mod published;
mod rate_limits;
mod recorders;
mod removal;
mod runs;
mod sign_in;
mod support;
mod turns;
