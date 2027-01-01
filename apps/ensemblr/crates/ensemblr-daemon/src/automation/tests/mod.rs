//! The automation engine, its checkout, its store and its requests, against
//! a fake remote (a local bare repository) and a driven clock.

mod engine;
mod fixture;
mod follow;
mod lifecycle;
mod machine;
mod moves;
mod pickup;
mod pickup_batch;
mod pickup_domains;
mod pickup_handover;
mod pickup_handover_kept;
mod pickup_handover_steered;
mod pickup_interrupted;
mod pickup_links;
mod pickup_machine;
mod pickup_publication_events;
mod pickup_publications;
mod pickup_sources;
mod pickup_starts;
mod pickup_triaged;
mod pickup_waiting;
mod removed;
mod requests;
mod security;
mod store;
