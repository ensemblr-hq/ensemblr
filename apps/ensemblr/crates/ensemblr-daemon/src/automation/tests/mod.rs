//! The automation engine, its checkout, its store and its requests, against
//! a fake remote (a local bare repository) and a driven clock.

mod engine;
mod fixture;
mod lifecycle;
mod machine;
mod moves;
mod pickup;
mod pickup_batch;
mod pickup_links;
mod pickup_machine;
mod pickup_sources;
mod pickup_starts;
mod pickup_waiting;
mod removed;
mod requests;
mod security;
mod store;
