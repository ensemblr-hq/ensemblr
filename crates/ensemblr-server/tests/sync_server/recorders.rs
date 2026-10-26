//! The two recorders of phase 16's fixtures, which ran once against a
//! server from before it (0.1.0, at `afa9fe3d`, whose schema is
//! `df2be998`'s), with this file and its `mod` line copied in:
//!
//! ```sh
//! SYNC_SERVER_WRITE_FIXTURES=<absolute dir> cargo nextest run -p ensemblr-server \
//!   --run-ignored only -E 'test(/^recorders::/)'
//! ```
//!
//! - [`record_server_0_1_database`] leaves a database as a 0.1 server
//!   left it, in `tests/fixtures/server-0.1.0/` (`migration.rs` opens it);
//! - [`record_old_client_answers`] keeps what a Concierge from before sends
//!   to sign in, list its Machines and hold turns, and what a 0.1 server
//!   answered, in `tests/fixtures/old_client/` (`old_clients.rs` asks a
//!   server from here the same).
//!
//! They use only what the 0.1 server's tests had. Never run them again to
//! make a test pass.

#![expect(
    clippy::unwrap_used,
    reason = "a recording that goes wrong should fail loudly"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_sync::wire::{MachineToken, RunRequest, TURN_LEASE, TurnClaim, WireEvent};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::copy_support::{
    BOB, account_of, copy_of, created, file, invited, publish, push, renamed, scratch_stored, task,
    upload,
};
use crate::support::{TestServer, machine};

/// Ada, whose Account the 0.1 database keeps two Machines of.
pub(crate) const ADA: &str = "ada@example.com";

/// The Machines of the 0.1 database: Ada's two, then Bob's.
pub(crate) const FIXTURE_MACHINES: [u128; 3] = [101, 102, 103];

/// The Machine the old client's exchanges are sent from, and its second.
pub(crate) const OLD_CLIENT_MACHINES: [u128; 2] = [201, 202];

/// What stands in for the code a sign-in sends, which differs each time.
pub(crate) const CODE: &str = "<code>";

/// The directory the recorders write into, or `None` to do nothing.
fn out(name: &str) -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("SYNC_SERVER_WRITE_FIXTURES")?);
    assert!(root.is_absolute(), "give an absolute directory");
    let out = root.join(name);
    fs::create_dir_all(&out).unwrap();
    Some(out)
}

fn write_json(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_string_pretty(value).unwrap() + "\n").unwrap();
}

/// Copies `from` and everything in it to `to`.
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// An event of `id` stored as the server's tombstone of it, which a
/// Machine sends after removing it.
fn tombstone(server: &TestServer, writer: u128, sequence: u64, id: Uuid) -> WireEvent {
    WireEvent {
        tombstone: true,
        payload: String::new(),
        ..renamed(server, writer, sequence, id)
    }
}

fn granted(claim: &TurnClaim) -> u64 {
    match claim {
        TurnClaim::Granted { lease, .. } => *lease,
        other => panic!("{other:?}"),
    }
}

/// Drives a 0.1 server through two Accounts and three Machines, then copies
/// its database and blobs into `server-0.1.0/`, with the Machines' tokens
/// in `tokens.json` so a test can act as them. It holds events, Task 2's
/// removal and the tombstones after it, blobs, a shared Task with a
/// Collaborator, a turn that ended without a release and a live one, a
/// Published copy and a run request.
#[test]
#[ignore = "writes the fixtures, which are made once, from a 0.1 server"]
fn record_server_0_1_database() {
    let Some(out) = out("server-0.1.0") else {
        return;
    };
    let server = TestServer::start();
    let [ada_mac, ada_laptop, bob_mac] = FIXTURE_MACHINES;
    let mac = server.machine_token(ADA, machine(ada_mac));
    let laptop = server.machine_token(ADA, machine(ada_laptop));
    let bob = server.machine_token(BOB, machine(bob_mac));
    let bob_account = account_of(&server, &bob);
    let notes = upload(&server, &mac, b"notes of the trip");
    push(
        &server,
        &mac,
        vec![
            created(&server, ada_mac, 1, task(1)),
            renamed(&server, ada_mac, 2, task(1)),
            scratch_stored(&server, (ada_mac, 3), task(1), notes),
            created(&server, ada_mac, 4, task(2)),
            invited(&server, (ada_mac, 5), task(1), (bob_account, BOB)),
            renamed(&server, ada_mac, 6, task(1)),
        ],
    );
    push(&server, &bob, vec![renamed(&server, bob_mac, 1, task(1))]);
    push(
        &server,
        &laptop,
        vec![renamed(&server, ada_laptop, 1, task(1))],
    );
    server
        .run(server.client().remove_task(&mac, task(2)))
        .unwrap();
    push(
        &server,
        &mac,
        vec![
            renamed(&server, ada_mac, 7, task(2)),
            tombstone(&server, ada_mac, 8, task(2)),
        ],
    );
    for token in [&mac, &laptop, &bob] {
        let pulled = server.post_as("/v1/events/pull", token.as_str(), &json!({ "holds": [] }));
        assert_eq!(pulled.status, 200, "{pulled:?}");
    }
    let client = server.client();
    granted(&server.run(client.claim_turn(&laptop, task(4))).unwrap());
    server.clock.advance(TURN_LEASE + Duration::from_secs(1));
    server.sweep_turns();
    granted(&server.run(client.claim_turn(&mac, task(1))).unwrap());
    publish(
        &server,
        &mac,
        &copy_of(
            task(1),
            "Plan my trip",
            vec![file("notes.md", b"notes of the trip", Some(notes))],
        ),
    );
    server
        .run(client.request_run(
            &laptop,
            &RunRequest {
                automation: Uuid::from_u128(7),
                home: machine(ada_mac),
            },
        ))
        .unwrap();

    let database = out.join("concierge.db");
    let _ = fs::remove_file(&database);
    rusqlite::Connection::open(server.database())
        .unwrap()
        .execute("VACUUM INTO ?1", [database.to_str().unwrap()])
        .unwrap();
    copy_tree(&server.blobs_dir(), &out.join("blobs"));
    write_json(
        &out.join("tokens.json"),
        &json!({
            "ada_mac": mac.as_str(),
            "ada_laptop": laptop.as_str(),
            "bob_mac": bob.as_str(),
        }),
    );
}

/// One request of the old client: its name, method, path, which of
/// [`OLD_CLIENT_MACHINES`] sends it (`None` for none), and its body.
pub(crate) struct Exchange {
    pub(crate) name: &'static str,
    pub(crate) method: &'static str,
    pub(crate) path: String,
    pub(crate) from: Option<usize>,
    pub(crate) body: Option<Value>,
}

/// What a Concierge from before sends to sign two Machines in, list them,
/// and claim, renew, take and let go of a turn, in order.
pub(crate) fn old_client_exchanges() -> Vec<Exchange> {
    let turn = format!("/v1/turns/{}", task(1));
    let sign_in = |n: usize| {
        json!({
            "email": ADA,
            "code": CODE,
            "machine": machine(OLD_CLIENT_MACHINES[n]).to_string(),
            "machine_name": format!("machine {n}"),
        })
    };
    let exchange = |name, method, path: &str, from, body| Exchange {
        name,
        method,
        path: path.to_owned(),
        from,
        body,
    };
    vec![
        exchange("server", "GET", "/v1/server", None, None),
        exchange(
            "code",
            "POST",
            "/v1/codes",
            None,
            Some(json!({ "email": ADA })),
        ),
        exchange("sign_in", "POST", "/v1/sign-in", None, Some(sign_in(0))),
        exchange(
            "second_code",
            "POST",
            "/v1/codes",
            None,
            Some(json!({ "email": ADA })),
        ),
        exchange(
            "second_sign_in",
            "POST",
            "/v1/sign-in",
            None,
            Some(sign_in(1)),
        ),
        exchange("account", "GET", "/v1/account", Some(0), None),
        exchange("claim", "POST", &turn, Some(0), None),
        exchange("turns", "GET", "/v1/turns", Some(1), None),
        exchange("renew", "PUT", &turn, Some(0), Some(json!({ "lease": 1 }))),
        exchange("taken", "POST", &turn, Some(1), None),
        exchange(
            "release",
            "DELETE",
            &format!("{turn}?lease=1"),
            Some(0),
            None,
        ),
        exchange("no_turns", "GET", "/v1/turns", Some(1), None),
    ]
}

/// Sends `exchanges` in order to `server`, as the old client does, and
/// answers each one's status and body, with what differs from run to run
/// put as placeholders ([`normalized`]).
pub(crate) fn send_old_client(server: &TestServer, exchanges: &[Exchange]) -> Vec<Value> {
    let mut tokens: Vec<String> = Vec::new();
    let mut account = None;
    let mut answers = Vec::new();
    for exchange in exchanges {
        let token = exchange.from.map(|n| tokens[n].clone());
        let body = exchange.body.clone().map(|mut body| {
            if body.get("code").is_some() {
                body["code"] = json!(server.code_for(ADA));
            }
            body
        });
        let answer = match (exchange.method, token.as_deref(), body) {
            ("GET", token, None) => server.get(&exchange.path, token),
            ("POST", None, Some(body)) => server.post(&exchange.path, &body),
            ("POST", Some(token), body) => {
                server.post_as(&exchange.path, token, &body.unwrap_or(Value::Null))
            }
            // The tests' server has no raw `PUT`; the client sends what
            // the old one did, and its answer reads back as it came.
            ("PUT", Some(token), Some(body)) => {
                let renewed = server.run(server.client().renew_turn(
                    &MachineToken::new(token.to_owned()),
                    task(1),
                    body["lease"].as_u64().unwrap(),
                ));
                answers.push(normalized(
                    json!({ "status": 200, "body": renewed.unwrap() }),
                    account.as_deref(),
                ));
                continue;
            }
            ("DELETE", Some(token), None) => server.delete(&exchange.path, token),
            other => panic!("no such exchange: {other:?}"),
        };
        if let Some(token) = answer.body["token"].as_str() {
            tokens.push(token.to_owned());
            account = answer.body["account"]["id"].as_str().map(str::to_owned);
        }
        let answer = json!({ "status": answer.status, "body": answer.body });
        answers.push(normalized(answer, account.as_deref()));
    }
    answers
}

/// `value` with what differs from run to run as placeholders: tokens,
/// times, and the Account's id.
pub(crate) fn normalized(value: Value, account: Option<&str>) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .into_iter()
                .map(|(key, value)| {
                    let value = match key.as_str() {
                        "token" => json!("<token>"),
                        "signed_in" | "last_seen" | "since" => json!("<time>"),
                        _ => normalized(value, account),
                    };
                    (key, value)
                })
                .collect::<Map<_, _>>(),
        ),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| normalized(item, account))
                .collect(),
        ),
        Value::String(text) if Some(text.as_str()) == account => json!("<account>"),
        other => other,
    }
}

/// Writes the old client's requests and a 0.1 server's answers into
/// `old_client/exchanges.json`.
#[test]
#[ignore = "writes the fixtures, which are made once, from a 0.1 server"]
fn record_old_client_answers() {
    let Some(out) = out("old_client") else {
        return;
    };
    let server = TestServer::start();
    let exchanges = old_client_exchanges();

    let answers = send_old_client(&server, &exchanges);

    let recorded: Vec<Value> = exchanges
        .iter()
        .zip(answers)
        .map(|(exchange, answer)| {
            json!({
                "name": exchange.name,
                "method": exchange.method,
                "path": exchange.path,
                "from": exchange.from,
                "request": exchange.body,
                "response": answer,
            })
        })
        .collect();
    write_json(&out.join("exchanges.json"), &Value::Array(recorded));
}
