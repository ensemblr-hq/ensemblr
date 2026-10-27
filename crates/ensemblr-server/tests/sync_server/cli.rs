//! The commands the server's host runs, against the database of a running
//! server.

use std::fs;
use std::process::{Command, Output};

use serde_json::json;

use crate::support::{Cli as _, TestServer, machine};

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn removing_an_account_removes_its_machines() {
    let server = TestServer::start();
    let first = server.sign_in(ADA, machine(1));
    let second = server.sign_in(ADA, machine(2));
    let bob = server.sign_in(BOB, machine(3));

    let listed = server.cli(&["accounts", "list"]);
    assert!(listed.status.success(), "{}", stderr(&listed));
    let table = stdout(&listed);
    assert!(table.starts_with("ADDRESS"), "{table}");
    assert!(table.contains(ADA) && table.contains(BOB), "{table}");

    let removed = server.cli(&["accounts", "remove", ADA]);
    assert!(removed.status.success(), "{}", stderr(&removed));
    assert_eq!(
        stdout(&removed).trim(),
        "Removed the Account ada@example.com, 2 Machines and 0 Published copies."
    );
    for token in [&first, &second] {
        assert_eq!(server.get("/v1/account", Some(token)).status, 401);
    }
    assert_eq!(server.machine_ids(&bob), [machine(3).to_string()]);
    assert!(!stdout(&server.cli(&["accounts", "list"])).contains(ADA));

    let again = server.cli(&["accounts", "remove", ADA]);
    assert!(!again.status.success());
    assert!(
        stderr(&again).contains("no Account has the address"),
        "{}",
        stderr(&again)
    );

    let sent = server.request_code(ADA);
    assert_eq!(sent.body["new_account"], true);
}

#[test]
fn removing_a_machine_signs_it_out() {
    let server = TestServer::start();
    let first = server.sign_in(ADA, machine(1));
    let second = server.sign_in(ADA, machine(2));
    server.sign_in(BOB, machine(3));
    let mut socket = server.connect_push(&second).unwrap();

    let listed = server.cli(&["machines", "list", "--account", ADA]);
    assert!(listed.status.success(), "{}", stderr(&listed));
    let table = stdout(&listed);
    assert!(table.contains(&machine(2).to_string()), "{table}");
    assert!(!table.contains(&machine(3).to_string()), "{table}");

    let removed = server.cli(&["machines", "remove", &machine(2).to_string()]);
    assert!(removed.status.success(), "{}", stderr(&removed));
    assert_eq!(
        stdout(&removed).trim(),
        format!("Signed out the Machine {}.", machine(2))
    );
    assert_eq!(server.get("/v1/account", Some(&second)).status, 401);
    assert_eq!(server.machine_ids(&first), [machine(1).to_string()]);
    assert_eq!(
        server.next_push(&mut socket),
        Some(json!({ "type": "signed_out" }))
    );

    let again = server.cli(&["machines", "remove", &machine(2).to_string()]);
    assert!(!again.status.success());
    let not_an_id = server.cli(&["machines", "remove", "nope"]);
    assert!(
        stderr(&not_an_id).contains("isn't a Machine id"),
        "{}",
        stderr(&not_an_id)
    );
}

#[test]
fn unpublishing_a_copy_that_isnt_there_fails() {
    let server = TestServer::start();
    let output = server.cli(&["unpublish", "nothing"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("no Published copy has the id nothing"));
}

#[test]
fn removing_an_account_signs_out_its_open_push_socket() {
    let server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    let mut socket = server.connect_push(&token).unwrap();
    let removed = server.cli(&["accounts", "remove", ADA]);
    assert!(removed.status.success(), "{}", stderr(&removed));
    assert_eq!(
        server.next_push(&mut socket),
        Some(json!({ "type": "signed_out" }))
    );
    assert_eq!(server.next_push(&mut socket), None);
}

#[test]
fn a_missing_database_is_refused_and_not_made() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("nowhere").join("concierge.db");
    let config = dir.path().join("config.toml");
    fs::write(
        &config,
        format!(
            "database = '{}'\n[mail]\ntransport = \"log\"\n",
            database.display()
        ),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_concierge-server"))
        .arg("--config")
        .arg(&config)
        .args(["accounts", "list"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let message = stderr(&output);
    assert!(
        message.contains(&format!("No database at {}", database.display())),
        "{message}"
    );
    assert!(message.contains("CONCIERGE_SERVER_CONFIG"), "{message}");
    assert!(!database.exists());
    assert!(!database.parent().unwrap().exists());
}

#[test]
fn an_empty_server_lists_nothing() {
    let server = TestServer::start();
    assert_eq!(
        stdout(&server.cli(&["accounts", "list"])).trim(),
        "No Accounts."
    );
    assert_eq!(
        stdout(&server.cli(&["machines", "list"])).trim(),
        "No Machines are signed in."
    );
}
