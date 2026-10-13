//! The Sync server, started in this process and asked over HTTP and its
//! push socket, and its CLI run against the same database.

mod cli;
mod machines;
mod rate_limits;
mod sign_in;
mod support;
