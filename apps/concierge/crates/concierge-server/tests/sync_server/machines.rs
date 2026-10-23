//! An Account's Machines: listing them, signing them out, and their push
//! sockets.

use std::thread;

use serde_json::json;

use crate::support::{PUSH_INTERVAL, TestServer, machine};

const ADA: &str = "ada@example.com";

#[test]
fn a_second_machine_signs_in_and_each_lists_the_other() {
    let server = TestServer::start();
    let first = server.sign_in(ADA, machine(1));
    let second = server.sign_in(ADA, machine(2));
    let both = [machine(1).to_string(), machine(2).to_string()];
    assert_eq!(server.machine_ids(&first), both);
    assert_eq!(server.machine_ids(&second), both);

    let account = server.get("/v1/account", Some(&first));
    assert_eq!(account.body["account"]["email"], ADA);
    let listed = &account.body["machines"][1];
    assert_eq!(listed["name"], format!("machine {}", machine(2)));
    assert!(listed["signed_in"].as_i64().unwrap() > 0);
    assert!(listed["last_seen"].as_i64().unwrap() > 0);
}

#[test]
fn one_machine_signs_the_other_out() {
    let server = TestServer::start();
    let first = server.sign_in(ADA, machine(1));
    let second = server.sign_in(ADA, machine(2));
    let mut socket = server.connect_push(&second).unwrap();

    let signed_out = server.delete(&format!("/v1/machines/{}", machine(2)), &first);
    assert_eq!(signed_out.status, 200, "{signed_out:?}");

    assert_eq!(
        server.next_push(&mut socket),
        Some(json!({ "type": "signed_out" }))
    );
    assert_eq!(server.next_push(&mut socket), None);
    let refused = server.get("/v1/account", Some(&second));
    assert_eq!(refused.status, 401);
    assert_eq!(refused.kind(), "signed_out");
    assert_eq!(server.machine_ids(&first), [machine(1).to_string()]);
}

#[test]
fn a_machine_signs_itself_out() {
    let server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    let signed_out = server.delete(&format!("/v1/machines/{}", machine(1)), &token);
    assert_eq!(signed_out.status, 200, "{signed_out:?}");
    assert_eq!(server.get("/v1/account", Some(&token)).status, 401);
}

#[test]
fn another_accounts_machine_is_not_found() {
    let server = TestServer::start();
    let ada = server.sign_in(ADA, machine(1));
    let bob = server.sign_in("bob@example.com", machine(2));
    for path in [
        format!("/v1/machines/{}", machine(2)),
        format!("/v1/machines/{}", machine(3)),
        "/v1/machines/not-an-id".to_owned(),
    ] {
        let refused = server.delete(&path, &ada);
        assert_eq!(refused.status, 404, "{path}: {refused:?}");
        assert_eq!(refused.kind(), "not_found");
    }
    assert_eq!(server.machine_ids(&bob), [machine(2).to_string()]);
}

#[test]
fn a_missing_or_unknown_token_is_signed_out() {
    let server = TestServer::start();
    let missing = server.get("/v1/account", None);
    assert_eq!(missing.status, 401);
    assert_eq!(missing.kind(), "signed_out");
    let unknown = server.get("/v1/account", Some("not-a-token"));
    assert_eq!(unknown.kind(), "signed_out");
    assert_eq!(server.connect_push("not-a-token").err(), Some(401));
}

#[test]
fn the_push_socket_closes_when_the_server_stops() {
    let mut server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    let mut socket = server.connect_push(&token).unwrap();
    server.restart_with(|_| {});
    assert_eq!(server.next_push(&mut socket), None);
}

#[test]
fn a_socket_that_leaves_two_pings_unanswered_is_closed() {
    let server = TestServer::start();
    let silent = server.sign_in(ADA, machine(1));
    let answering = server.sign_in(ADA, machine(2));
    let mut silent_socket = server.connect_push_raw(&silent).unwrap();
    let mut answering_socket = server.connect_push(&answering).unwrap();
    // Pings go out every 200 ms; after three intervals the silent socket
    // has left two of them unanswered.
    thread::sleep(PUSH_INTERVAL * 6);
    assert_eq!(server.next_raw_push(&mut silent_socket), None);

    let signed_out = server.delete(&format!("/v1/machines/{}", machine(2)), &silent);
    assert_eq!(signed_out.status, 200, "{signed_out:?}");
    assert_eq!(
        server.next_push(&mut answering_socket),
        Some(json!({ "type": "signed_out" })),
        "the socket that answered stayed open"
    );
}

#[test]
fn a_message_over_4_kib_closes_the_socket() {
    let server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    let mut socket = server.connect_push_raw(&token).unwrap();
    server.send_raw(&mut socket, "x".repeat(5 * 1024));
    assert_eq!(server.next_raw_push(&mut socket), None);
}

#[test]
fn control_and_bidi_characters_never_reach_the_other_machines() {
    let server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    server.request_code(ADA);
    let signed_in = server.post(
        "/v1/sign-in",
        &json!({
            "email": ADA,
            "code": server.code_for(ADA),
            "machine": machine(2).to_string(),
            "machine_name": "\u{1b}]0;owned\u{7}lap\u{202E}top\n",
        }),
    );
    assert_eq!(signed_in.status, 200, "{signed_in:?}");
    let account = server.get("/v1/account", Some(&token));
    assert_eq!(account.body["machines"][1]["name"], "]0;ownedlaptop");
}
