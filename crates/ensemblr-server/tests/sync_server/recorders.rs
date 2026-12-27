//! What made phase 16's committed fixtures, and what replays them. The
//! recorders `record_server_0_1_database` and `record_old_client_answers`
//! ran once against a 0.1.0 server (`afa9fe3d`, whose schema is
//! `df2be998`'s); git keeps them. Their output is in
//! `tests/fixtures/server-0.1.0/` (`migration.rs` opens it) and
//! `tests/fixtures/old_client/` (`old_clients.rs` asks a server from here
//! the same). Never record them again to make a test pass.

#![expect(
    clippy::unwrap_used,
    reason = "a recording that goes wrong should fail loudly"
)]

use ensemblr_sync::wire::MachineToken;
use serde_json::{Map, Value, json};

use crate::copy_support::task;
use crate::support::{TestServer, machine};

/// Ada, whose Account the 0.1 database keeps two Machines of.
pub(crate) const ADA: &str = "ada@example.com";

/// The Machines of the 0.1 database: Ada's two, then Bob's.
pub(crate) const FIXTURE_MACHINES: [u128; 3] = [101, 102, 103];

/// The Machine the old client's exchanges are sent from, and its second.
pub(crate) const OLD_CLIENT_MACHINES: [u128; 2] = [201, 202];

/// What stands in for the code a sign-in sends, which differs each time.
pub(crate) const CODE: &str = "<code>";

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
