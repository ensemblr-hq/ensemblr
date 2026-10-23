//! The Sync server, started in this process and asked over HTTP and its
//! push socket, and its CLI run against the same database.

mod account_deletion;
mod blobs;
mod cli;
mod collaborators;
mod copy_support;
mod envelope;
mod events;
mod machines;
mod main_client;
mod opaque;
mod published;
mod rate_limits;
mod removal;
mod runs;
mod sign_in;
mod support;
mod turns;
