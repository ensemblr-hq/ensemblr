//! What a Concierge from before phase 16 sends to sign in, list its
//! Machines and hold turns, answered by a server from here as a 0.1 server
//! answered it (`tests/fixtures/old_client/`, written by
//! `recorders::record_old_client_answers`). Such a client says no app, so
//! it runs Concierge, and nothing it reads changed: `GET /v1/server` names
//! a newer version, the apps it keeps apart and that it takes moved things
//! back, which it doesn't read.

#![expect(
    clippy::unwrap_used,
    reason = "an unexpected answer should fail a test"
)]

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::recorders::{old_client_exchanges, send_old_client};
use crate::support::TestServer;

fn recorded() -> Vec<Value> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/old_client/exchanges.json");
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn a_concierge_from_before_is_answered_as_a_0_1_server_answered_it() {
    let recorded = recorded();
    let exchanges = old_client_exchanges();
    assert_eq!(recorded.len(), exchanges.len());
    let server = TestServer::start();

    let answers = send_old_client(&server, &exchanges);

    for ((exchange, recorded), mut answer) in exchanges.iter().zip(&recorded).zip(answers) {
        assert_eq!(recorded["name"], exchange.name);
        assert_eq!(recorded["path"], exchange.path.as_str());
        assert_eq!(
            recorded["request"],
            json!(exchange.body),
            "{}",
            exchange.name
        );
        if exchange.name == "server" {
            // What a server from here says beyond 0.1's, and nothing else.
            let body = answer["body"].as_object_mut().unwrap();
            assert_eq!(body.remove("apps"), Some(json!(["concierge", "ensemblr"])));
            assert_eq!(body.remove("takes_back"), Some(json!(true)));
            let version = body.insert("version".to_owned(), json!("0.1.0"));
            assert_eq!(version, Some(json!(env!("CARGO_PKG_VERSION"))));
        }
        assert_eq!(
            answer, recorded["response"],
            "{} is answered otherwise",
            exchange.name
        );
    }
}
