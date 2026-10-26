//! Each app's Machines kept apart (phase 16): one Account with Concierge's
//! and Ensemblr's Machines, where each pulls, lists turns and hears pushes
//! of its own app's Machines only, and a shared subject of one app reaches
//! only that app's Machines of its Collaborator.

#![expect(
    clippy::unwrap_used,
    reason = "an unexpected answer should fail a test"
)]

use ensemblr_sync::wire::{App, MachineToken, TurnClaim};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::copy_support::{account_of, created, invited, push, renamed};
use crate::support::{Cli as _, PushSocket, TestServer, machine};

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";

/// A Concierge Task.
const TASK: Uuid = Uuid::from_u128(0x7a5c);
/// An Ensemblr Workspace.
const WORKSPACE: Uuid = Uuid::from_u128(0x3e5e);

fn concierge(server: &TestServer, email: &str, n: u128) -> MachineToken {
    server.machine_token(email, machine(n))
}

fn ensemblr(server: &TestServer, email: &str, n: u128) -> MachineToken {
    MachineToken::new(server.sign_in_as(email, machine(n), App::Ensemblr))
}

/// What `token`'s Machine pulls when it holds nothing.
pub(crate) fn pull(server: &TestServer, token: &MachineToken) -> Value {
    let answer = server.post_as("/v1/events/pull", token.as_str(), &json!({ "holds": [] }));
    assert_eq!(answer.status, 200, "{answer:?}");
    answer.body
}

/// The Machine of each event in `events`, in order.
fn writers(events: &Value) -> Vec<String> {
    events
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["machine"].as_str().unwrap().to_owned())
        .collect()
}

/// The subjects of the turns `token`'s Machine sees running.
fn turns(server: &TestServer, token: &MachineToken) -> Vec<Uuid> {
    server
        .run(server.client().turns(token))
        .unwrap()
        .turns
        .into_iter()
        .map(|turn| turn.task)
        .collect()
}

fn lease(claim: &TurnClaim) -> u64 {
    match claim {
        TurnClaim::Granted { lease, .. } => *lease,
        other => panic!("{other:?}"),
    }
}

fn next_type(server: &TestServer, socket: &mut PushSocket) -> String {
    server.next_push(socket).unwrap()["type"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn the_account_lists_every_machine_and_names_ensemblrs_app() {
    let server = TestServer::start();
    let mac = concierge(&server, ADA, 1);
    ensemblr(&server, ADA, 2);
    ensemblr(&server, ADA, 3);

    let account = server.get("/v1/account", Some(mac.as_str()));

    let machines = account.body["machines"].as_array().unwrap();
    assert_eq!(machines.len(), 3);
    assert!(machines[0].get("app").is_none(), "{}", machines[0]);
    assert_eq!(machines[1]["app"], "ensemblr");
    assert_eq!(machines[2]["app"], "ensemblr");
}

#[test]
fn the_host_lists_each_machine_with_its_app() {
    let server = TestServer::start();
    concierge(&server, ADA, 1);
    ensemblr(&server, ADA, 2);

    let listed = server.cli(&["machines", "list"]);

    assert!(listed.status.success());
    let table = String::from_utf8_lossy(&listed.stdout).into_owned();
    let row = |n: u128| {
        table
            .lines()
            .find(|line| line.contains(&machine(n).to_string()))
            .unwrap_or_default()
            .to_owned()
    };
    assert!(
        table.lines().next().unwrap_or_default().contains("APP"),
        "{table}"
    );
    assert!(row(1).contains(" concierge "), "{table}");
    assert!(row(2).contains(" ensemblr "), "{table}");
}

#[test]
fn a_sign_in_with_an_app_the_server_doesnt_know_is_refused() {
    let server = TestServer::start();
    assert_eq!(server.request_code(ADA).status, 200);

    let answer = server.post(
        "/v1/sign-in",
        &json!({
            "email": ADA,
            "code": server.code_for(ADA),
            "machine": machine(1).to_string(),
            "machine_name": "workstation",
            "app": "zed",
        }),
    );

    assert_eq!(answer.status, 400, "{answer:?}");
    assert_eq!(answer.kind(), "invalid_request");
}

#[test]
fn each_app_pulls_only_its_own_machines_events() {
    let server = TestServer::start();
    let (mac, laptop) = (concierge(&server, ADA, 1), concierge(&server, ADA, 4));
    let (desk, tower) = (ensemblr(&server, ADA, 2), ensemblr(&server, ADA, 3));
    push(&server, &mac, vec![created(&server, 1, 1, TASK)]);
    push(&server, &desk, vec![created(&server, 2, 1, WORKSPACE)]);

    let ensemblrs = pull(&server, &tower);
    let concierges = pull(&server, &laptop);

    assert_eq!(writers(&ensemblrs["events"]), [machine(2).to_string()]);
    assert_eq!(writers(&concierges["events"]), [machine(1).to_string()]);
    // Each still hears how far the server holds its own.
    assert_eq!(pull(&server, &desk)["yours"], 1);
    assert_eq!(
        writers(&pull(&server, &desk)["events"]),
        Vec::<String>::new()
    );
}

#[test]
fn pushes_and_turns_stay_in_their_app() {
    let server = TestServer::start();
    let (mac, laptop) = (concierge(&server, ADA, 1), concierge(&server, ADA, 4));
    let (desk, tower) = (ensemblr(&server, ADA, 2), ensemblr(&server, ADA, 3));
    let mut laptop_hears = server.connect_push(laptop.as_str()).unwrap();
    let mut tower_hears = server.connect_push(tower.as_str()).unwrap();

    // Ensemblr's Machines hear Ensemblr's events and leases.
    push(&server, &desk, vec![created(&server, 2, 1, WORKSPACE)]);
    assert_eq!(next_type(&server, &mut tower_hears), "events");
    let held = lease(
        &server
            .run(server.client().claim_turn(&desk, WORKSPACE))
            .unwrap(),
    );
    assert_eq!(next_type(&server, &mut tower_hears), "turn_started");
    assert_eq!(turns(&server, &tower), [WORKSPACE]);
    assert_eq!(turns(&server, &laptop), Vec::<Uuid>::new());

    // Concierge's hear Concierge's, and nothing of Ensemblr's came first.
    push(&server, &mac, vec![created(&server, 1, 1, TASK)]);
    assert_eq!(next_type(&server, &mut laptop_hears), "events");
    let task_lease = lease(&server.run(server.client().claim_turn(&mac, TASK)).unwrap());
    assert_eq!(next_type(&server, &mut laptop_hears), "turn_started");
    assert_eq!(turns(&server, &laptop), [TASK]);
    assert_eq!(turns(&server, &tower), [WORKSPACE]);

    server
        .run(server.client().release_turn(&desk, WORKSPACE, held))
        .unwrap();
    server
        .run(server.client().release_turn(&mac, TASK, task_lease))
        .unwrap();
    // Each hears its own app's turn end and nothing of the other's.
    let ended = server.next_push(&mut tower_hears).unwrap();
    assert_eq!(ended["type"], "turn_ended");
    assert_eq!(ended["task"], WORKSPACE.to_string());
    let ended = server.next_push(&mut laptop_hears).unwrap();
    assert_eq!(ended["type"], "turn_ended");
    assert_eq!(ended["task"], TASK.to_string());
}

#[test]
fn a_lease_that_runs_out_is_ended_for_its_own_apps_machines() {
    let server = TestServer::start();
    let laptop = concierge(&server, ADA, 4);
    let (desk, tower) = (ensemblr(&server, ADA, 2), ensemblr(&server, ADA, 3));
    let mut laptop_hears = server.connect_push(laptop.as_str()).unwrap();
    let mut tower_hears = server.connect_push(tower.as_str()).unwrap();
    lease(
        &server
            .run(server.client().claim_turn(&desk, WORKSPACE))
            .unwrap(),
    );
    assert_eq!(next_type(&server, &mut tower_hears), "turn_started");

    server
        .clock
        .advance(ensemblr_sync::wire::TURN_LEASE + std::time::Duration::from_secs(1));
    server.sweep_turns();

    let ended = server.next_push(&mut tower_hears).unwrap();
    assert_eq!(ended["type"], "turn_ended");
    assert_eq!(ended["cut_off"], true);
    // The Concierge Machine heard none of it: the first thing it hears is
    // its own Account's next Concierge event.
    let mac = concierge(&server, ADA, 1);
    push(&server, &mac, vec![created(&server, 1, 1, TASK)]);
    assert_eq!(next_type(&server, &mut laptop_hears), "events");
}

#[test]
fn a_shared_ensemblr_workspace_reaches_only_the_collaborators_ensemblr_machines() {
    let server = TestServer::start();
    let desk = ensemblr(&server, ADA, 2);
    let (bob_mac, bob_desk) = (concierge(&server, BOB, 5), ensemblr(&server, BOB, 6));
    let bob = account_of(&server, &bob_mac);
    let mut mac_hears = server.connect_push(bob_mac.as_str()).unwrap();
    let mut desk_hears = server.connect_push(bob_desk.as_str()).unwrap();

    push(
        &server,
        &desk,
        vec![
            created(&server, 2, 1, WORKSPACE),
            invited(&server, (2, 2), WORKSPACE, (bob, BOB)),
            renamed(&server, 2, 3, WORKSPACE),
        ],
    );

    assert_eq!(next_type(&server, &mut desk_hears), "events");
    let shared = pull(&server, &bob_desk)["shared"].clone();
    assert_eq!(shared.as_array().unwrap().len(), 3, "{shared}");
    assert!(pull(&server, &bob_mac).get("shared").is_none());

    server
        .run(server.client().typing(&desk, WORKSPACE, true))
        .unwrap();
    assert_eq!(next_type(&server, &mut desk_hears), "typing");
    lease(
        &server
            .run(server.client().claim_turn(&desk, WORKSPACE))
            .unwrap(),
    );
    assert_eq!(next_type(&server, &mut desk_hears), "turn_started");
    assert_eq!(turns(&server, &bob_desk), [WORKSPACE]);
    assert_eq!(turns(&server, &bob_mac), Vec::<Uuid>::new());

    // Bob's Concierge Machine heard none of it.
    let bob_laptop = concierge(&server, BOB, 7);
    push(&server, &bob_laptop, vec![created(&server, 7, 1, TASK)]);
    assert_eq!(next_type(&server, &mut mac_hears), "events");
}
