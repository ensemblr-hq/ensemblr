//! Runs a Machine asks an Automation's Run machines to start (ADR 0078, 0092).

use ensemblr_sync::wire::{ErrorKind, RunRequest, RunRequestId};
use uuid::Uuid;

use crate::support::{TestServer, assert_none, machine};

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";

fn automation(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn ask(home: u128, automation_n: u128) -> RunRequest {
    RunRequest {
        automation: automation(automation_n),
        home: machine(home),
    }
}

#[test]
fn a_request_reaches_the_home_machines_socket_and_its_list() {
    let server = TestServer::start();
    let home = server.machine_token(ADA, machine(1));
    let asker = server.machine_token(ADA, machine(2));
    let mut hears = server.connect_push(home.as_str()).unwrap();
    let client = server.client();

    let requested = server.run(client.request_run(&asker, &ask(1, 7))).unwrap();

    let pushed = server.next_push(&mut hears).unwrap();
    assert_eq!(pushed["type"], "run_requested");
    let request = &pushed["request"];
    assert_eq!(request["id"], requested.id.to_string());
    assert_eq!(request["automation"], automation(7).to_string());
    assert_eq!(request["requested_by"]["id"], machine(2).to_string());
    assert_eq!(
        request["requested_by"]["name"],
        format!("machine {}", machine(2))
    );
    assert!(request["requested_at"].as_i64().unwrap() > 0);
    let waiting = server.run(client.run_requests(&home)).unwrap().requests;
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].id, requested.id);
    assert_eq!(waiting[0].automation, automation(7));
    assert_eq!(waiting[0].requested_by.id, machine(2));
}

#[test]
fn a_request_made_the_moment_a_socket_opens_reaches_it() {
    let server = TestServer::start();
    let home = server.machine_token(ADA, machine(1));
    let asker = server.machine_token(ADA, machine(2));
    let client = server.client();
    // A socket the server took in only after the request went out would
    // hear nothing, so each round opens a new one and asks at once.
    for round in 0..30 {
        let mut hears = server.connect_push(home.as_str()).unwrap();

        let requested = server.run(client.request_run(&asker, &ask(1, 7))).unwrap();

        let pushed = server.next_push(&mut hears).unwrap();
        assert_eq!(pushed["type"], "run_requested", "round {round}");
        assert_eq!(pushed["request"]["id"], requested.id.to_string());
    }
}

#[test]
fn requests_wait_for_a_home_machine_that_is_offline_oldest_first() {
    let server = TestServer::start();
    let home = server.machine_token(ADA, machine(1));
    let asker = server.machine_token(ADA, machine(2));
    let client = server.client();

    let first = server.run(client.request_run(&asker, &ask(1, 7))).unwrap();
    let second = server.run(client.request_run(&asker, &ask(1, 8))).unwrap();

    let waiting = server.run(client.run_requests(&home)).unwrap().requests;
    let ids: Vec<RunRequestId> = waiting.iter().map(|request| request.id).collect();
    assert_eq!(ids, [first.id, second.id]);
    assert_ne!(first.id, second.id);
    assert_none(&server.run(client.run_requests(&asker)).unwrap().requests);
}

#[test]
fn acknowledging_a_request_forgets_it_and_only_its_home_machine_may() {
    let server = TestServer::start();
    let home = server.machine_token(ADA, machine(1));
    let asker = server.machine_token(ADA, machine(2));
    let client = server.client();
    let requested = server.run(client.request_run(&asker, &ask(1, 7))).unwrap();

    let by_the_asker = server
        .run(client.ack_run_request(&asker, requested.id))
        .unwrap_err();
    assert_eq!(by_the_asker.kind(), Some(ErrorKind::NotFound));
    assert_eq!(
        server
            .run(client.run_requests(&home))
            .unwrap()
            .requests
            .len(),
        1
    );

    server
        .run(client.ack_run_request(&home, requested.id))
        .unwrap();
    assert_none(&server.run(client.run_requests(&home)).unwrap().requests);
    let again = server
        .run(client.ack_run_request(&home, requested.id))
        .unwrap_err();
    assert_eq!(again.kind(), Some(ErrorKind::NotFound));
}

#[test]
fn a_request_past_the_accounts_cap_is_refused_until_one_is_acknowledged() {
    // The server's `MAX_WAITING_RUN_REQUESTS`.
    const CAP: usize = 1000;
    let server = TestServer::start();
    let home = server.machine_token(ADA, machine(1));
    let asker = server.machine_token(ADA, machine(2));
    let client = server.client();
    for n in 0..CAP {
        let home = 1 + u128::from(n % 2 == 0);
        server
            .run(client.request_run(&asker, &ask(home, 7)))
            .unwrap();
    }

    let refused = server
        .run(client.request_run(&asker, &ask(1, 8)))
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::AccountFull), "{refused}");

    let waiting = server.run(client.run_requests(&home)).unwrap().requests;
    assert_eq!(waiting.len(), CAP / 2);
    server
        .run(client.ack_run_request(&home, waiting[0].id))
        .unwrap();
    server.run(client.request_run(&asker, &ask(1, 8))).unwrap();
}

#[test]
fn a_home_machine_outside_the_account_is_not_found() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    server.machine_token(BOB, machine(2));
    let client = server.client();

    let other_account = server
        .run(client.request_run(&ada, &ask(2, 7)))
        .unwrap_err();
    let nobody = server
        .run(client.request_run(&ada, &ask(9, 7)))
        .unwrap_err();

    assert_eq!(other_account.kind(), Some(ErrorKind::NotFound));
    assert_eq!(nobody.kind(), Some(ErrorKind::NotFound));
}

#[test]
fn a_request_for_a_home_machine_that_was_signed_out_goes_with_it() {
    let server = TestServer::start();
    server.machine_token(ADA, machine(1));
    let asker = server.machine_token(ADA, machine(2));
    let client = server.client();
    server.run(client.request_run(&asker, &ask(1, 7))).unwrap();

    server
        .run(client.sign_out_machine(&asker, machine(1)))
        .unwrap();

    // The same Machine id signs in again, new: nothing waits for it.
    let back = server.machine_token(ADA, machine(1));
    assert_none(&server.run(client.run_requests(&back)).unwrap().requests);
}

#[test]
fn a_request_outlives_the_machine_that_asked() {
    let server = TestServer::start();
    let home = server.machine_token(ADA, machine(1));
    let asker = server.machine_token(ADA, machine(2));
    let other = server.machine_token(ADA, machine(3));
    let client = server.client();
    server.run(client.request_run(&asker, &ask(1, 7))).unwrap();

    server
        .run(client.sign_out_machine(&other, machine(2)))
        .unwrap();

    let waiting = server.run(client.run_requests(&home)).unwrap().requests;
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].requested_by.id, machine(2));
    assert_eq!(
        waiting[0].requested_by.name,
        format!("machine {}", machine(2))
    );
}

#[test]
fn an_id_in_a_path_that_isnt_one_is_refused() {
    let server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    for (path, status, kind) in [
        ("/v1/turns/not-a-task", 400, "invalid_request"),
        ("/v1/runs/nope", 404, "not_found"),
    ] {
        let answer = server.delete(path, &token);
        assert_eq!((answer.status, answer.kind()), (status, kind), "{path}");
    }
}
