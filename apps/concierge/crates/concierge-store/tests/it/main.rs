//! Every integration test of this crate, linked into one binary.

mod accounts;
mod automations;
mod common;
mod composer;
mod connectors;
mod converge;
mod ensemblr_projects;
#[expect(
    clippy::unwrap_used,
    reason = "fixed text that builds the test events; a bad one fails the test"
)]
#[path = "../../../concierge-event/tests/support/every_variant.rs"]
mod every_variant;
mod folder_modes;
mod harness;
mod hashes;
mod main_database;
mod moved_elsewhere;
mod permissions;
mod removal;
mod replay;
mod replication;
mod scope_removal;
mod sealing;
mod search_speed;
mod sharing;
mod skills;
mod store;
mod synced;
