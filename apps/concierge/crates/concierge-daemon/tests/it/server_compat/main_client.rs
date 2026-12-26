//! What a Machine running Concierge's `master` (commit b4ff6402) sends and
//! gets back, pinned in `tests/fixtures/main_client/` before the log moved
//! to `ensemblr-event` and `ensemblr-log` (TSC-315). A server built from
//! here must answer those requests as `master`'s did, so Machines that
//! haven't updated keep syncing.
//!
//! The requests were written once with `master`'s wire types, and the
//! answers are the ones `master`'s server gave; never write them again to
//! make this test pass. The checker sends the requests as JSON, so none of
//! this branch's wire types is involved.

#![expect(
    clippy::unwrap_used,
    reason = "a request that isn't what the test expects should fail it"
)]

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_server::testing::{TestServer, machine};
use serde_json::{Value, json};

const ADA: &str = "ada@example.com";

/// Each exchange: its name, the path, and which of the Account's two
/// Machines sends it, in the order they are sent.
const EXCHANGES: [(&str, &str, u128); 3] = [
    ("push", "/v1/events", 1),
    ("missing", "/v1/blobs/missing", 1),
    ("pull", "/v1/events/pull", 2),
];

pub(crate) fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/server_compat/fixtures/main_client")
}

pub(crate) fn read(directory: &Path, name: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(directory.join(name)).unwrap()).unwrap()
}

/// Sends every exchange's request from `requests` to a new server, as the
/// Machines of one Account, and answers what the server said to each.
fn exchange(requests: impl Fn(&str) -> Value) -> Vec<(&'static str, Value)> {
    exchange_on(&TestServer::start(), ADA, requests)
}

/// The same on `server`, as the Machines of `email`'s Account.
pub(crate) fn exchange_on(
    server: &TestServer,
    email: &str,
    requests: impl Fn(&str) -> Value,
) -> Vec<(&'static str, Value)> {
    let tokens = [
        server.sign_in(email, machine(1)),
        server.sign_in(email, machine(2)),
    ];
    EXCHANGES
        .into_iter()
        .map(|(name, path, from)| {
            let token = &tokens[usize::try_from(from - 1).unwrap()];
            let answer = server.post_as(path, token, &requests(name));
            (
                name,
                json!({ "status": answer.status, "body": answer.body }),
            )
        })
        .collect()
}

#[test]
fn a_server_from_here_answers_a_machine_running_main_as_mains_did() {
    let directory = fixtures();

    let answers = exchange(|name| read(&directory, &format!("{name}.request.json")));

    answered_as_main_was(&answers);
}

/// Fails unless `answers` are what `master`'s server answered.
pub(crate) fn answered_as_main_was(answers: &[(&'static str, Value)]) {
    let directory = fixtures();
    for (name, answer) in answers {
        let expected = read(&directory, &format!("{name}.response.json"));
        assert_eq!(answer, &expected, "{name} is answered otherwise");
    }
}
