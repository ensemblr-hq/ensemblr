//! A database a 0.1 server left (`tests/fixtures/server-0.1.0/`, written by
//! `recorders::record_server_0_1_database`), opened by a server from here:
//! the schema moves on, everything in it is Concierge's, Concierge's
//! Machines keep working, and an Ensemblr Machine signed in since gets
//! none of it. Each test opens its own copy.

#![expect(
    clippy::unwrap_used,
    reason = "an unexpected answer should fail a test"
)]

use std::path::PathBuf;

use ensemblr_sync::wire::{App, MachineToken, TurnClaim};
use rusqlite::Connection;
use serde_json::Value;
use uuid::Uuid;

use crate::apps::pull;
use crate::copy_support::{BOB, created, push, renamed, task};
use crate::recorders::{ADA, FIXTURE_MACHINES};
use crate::support::{TestServer, assert_none, machine};

/// The schema a 0.1 server wrote, and the one this server writes.
const SCHEMA_0_1: i64 = 7;
const SCHEMA_NOW: i64 = 11;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/server-0.1.0")
}

fn server() -> TestServer {
    TestServer::start_from(&fixture().join("concierge.db"))
}

/// The token the fixture's Machine `name` signed in with.
fn token(name: &str) -> MachineToken {
    let tokens: Value =
        serde_json::from_str(&std::fs::read_to_string(fixture().join("tokens.json")).unwrap())
            .unwrap();
    MachineToken::new(tokens[name].as_str().unwrap().to_owned())
}

fn count(events: &Value) -> usize {
    events.as_array().map_or(0, Vec::len)
}

fn user_version(connection: &Connection) -> i64 {
    connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn the_fixture_is_a_0_1_servers_database() {
    let connection = Connection::open(fixture().join("concierge.db")).unwrap();
    assert_eq!(user_version(&connection), SCHEMA_0_1);
    let apps: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('machines') WHERE name = 'app'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(apps, 0);
}

#[test]
fn every_row_of_a_0_1_database_is_concierges_once_it_moves_on() {
    let server = server();
    let connection = Connection::open(server.database()).unwrap();

    assert_eq!(user_version(&connection), SCHEMA_NOW);
    for (table, rows) in [
        ("machines", 3),
        ("event_heads", 3),
        ("turns", 2),
        ("shared_tasks", 1),
    ] {
        let (all, concierges): (i64, i64) = connection
            .query_row(
                &format!("SELECT COUNT(*), COUNT(*) FILTER (WHERE app = 'concierge') FROM {table}"),
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!((all, concierges), (rows, rows), "{table}");
    }
    let events: i64 = connection
        .query_row("SELECT COUNT(*) FROM events", [], |row| row.get(0))
        .unwrap();
    assert_eq!(events, 10);
    // ADR 0202: each stream's total is what its events' rows are charged.
    let (counted, stored): (i64, i64) = connection
        .query_row(
            "SELECT (SELECT SUM(bytes) FROM event_heads),
                    (SELECT SUM(512 + length(CAST(key AS BLOB)) + length(payload)
                                + coalesce(length(CAST(sealed AS BLOB)), 0)
                                + 128 * (SELECT count(*) FROM event_blobs b
                                         WHERE b.position = events.position))
                     FROM events)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert!(stored > 0);
    assert_eq!(counted, stored);
}

#[test]
fn concierges_machines_keep_syncing_on_a_migrated_database() {
    let server = server();
    let (mac, laptop, bob) = (token("ada_mac"), token("ada_laptop"), token("bob_mac"));
    let [ada_mac, ada_laptop, _] = FIXTURE_MACHINES;

    let account = server.get("/v1/account", Some(mac.as_str()));
    assert_eq!(account.status, 200, "{account:?}");
    let machines = account.body["machines"].as_array().unwrap();
    assert_eq!(machines.len(), 2);
    assert!(machines.iter().all(|machine| machine.get("app").is_none()));
    // The laptop gets the Mac's events, the removed Task's as tombstones.
    let pulled = pull(&server, &laptop);
    assert_eq!(count(&pulled["events"]), 8);
    assert_eq!(pulled["yours"], 1);
    // Bob still gets what Ada shares with him.
    assert_eq!(count(&pull(&server, &bob)["shared"]), 6);
    // And the Mac pushes on from where it was.
    push(&server, &mac, vec![renamed(&server, ada_mac, 9, task(1))]);
    assert_eq!(count(&pull(&server, &laptop)["events"]), 9);
    let claim = server
        .run(server.client().claim_turn(&laptop, task(3)))
        .unwrap();
    assert!(matches!(claim, TurnClaim::Granted { .. }), "{claim:?}");
    let turns = server.run(server.client().turns(&mac)).unwrap().turns;
    assert!(
        turns
            .iter()
            .any(|turn| turn.task == task(3) && turn.machine == machine(ada_laptop)),
        "{turns:?}"
    );
}

#[test]
fn an_ensemblr_machine_signed_in_to_a_migrated_database_gets_nothing_of_concierges() {
    let server = server();
    let (mac, laptop) = (token("ada_mac"), token("ada_laptop"));
    let [ada_mac, _, _] = FIXTURE_MACHINES;
    let desk = MachineToken::new(server.sign_in_as(ADA, machine(110), App::Ensemblr));
    let bob_desk = MachineToken::new(server.sign_in_as(BOB, machine(111), App::Ensemblr));
    let mut desk_hears = server.connect_push(desk.as_str()).unwrap();

    let pulled = pull(&server, &desk);
    assert_eq!(count(&pulled["events"]), 0);
    assert!(pulled.get("shared").is_none(), "{pulled}");
    assert_eq!(count(&pull(&server, &bob_desk)["shared"]), 0);
    server
        .run(server.client().claim_turn(&laptop, task(3)))
        .unwrap();
    assert_none(&server.run(server.client().turns(&desk)).unwrap().turns);

    // The Mac's next event is no news to the desk: the first thing it hears
    // is another Ensemblr Machine's.
    push(&server, &mac, vec![renamed(&server, ada_mac, 9, task(1))]);
    let tower = MachineToken::new(server.sign_in_as(ADA, machine(112), App::Ensemblr));
    push(
        &server,
        &tower,
        vec![created(&server, 112, 1, Uuid::from_u128(0x3e5e))],
    );
    assert_eq!(server.next_push(&mut desk_hears).unwrap()["type"], "events");
    assert_eq!(count(&pull(&server, &desk)["events"]), 1);
}
