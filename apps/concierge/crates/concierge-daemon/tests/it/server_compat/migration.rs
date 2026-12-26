//! `master`'s Machines against a server that moved on from a 0.1 server's
//! database (phase 16): the database `ensemblr-server` keeps as its
//! fixture, opened by a server from here, answers `master`'s requests as
//! `master`'s server answered them on a new database.

use std::path::PathBuf;

use super::main_client::{answered_as_main_was, exchange_on, fixtures, read};
use ensemblr_server::testing::TestServer;

/// A new Account on the migrated database, so its answers are a new
/// Account's, as `master`'s were.
const EVE: &str = "eve@example.com";

fn database() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../crates/ensemblr-server/tests/fixtures/server-0.1.0/concierge.db")
}

#[test]
fn a_server_moved_on_from_a_0_1_database_answers_main_as_mains_did() {
    let server = TestServer::start_from(&database());
    let directory = fixtures();

    let answers = exchange_on(&server, EVE, |name| {
        read(&directory, &format!("{name}.request.json"))
    });

    answered_as_main_was(&answers);
}
