//! The server reads an envelope and never a payload (ADR 0098): what it
//! stores, shares, removes and frees comes from the envelope alone, over
//! payloads that are noise to it.

#![expect(
    clippy::unwrap_used,
    reason = "a request that isn't what the test expects should fail it"
)]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use concierge_core::{MachineId, TaskId};
use concierge_event::{BlobHash, Hlc};
use concierge_server::Clock as _;
use concierge_sync::wire::{
    ErrorKind, EventBatch, Held, MachineToken, PullRequest, Pulled, WireEvent,
};
use rusqlite::Connection;
use serde_json::json;
use uuid::Uuid;

use crate::copy_support::{ADA, BOB, account_of, on_disk, task, upload};
use crate::envelope::{opaque, scope};
use crate::support::{TestServer, address, assert_none, machine};

const CY: &str = "cy@example.com";

/// Bytes that are no JSON and no text, as ciphertext is.
fn noise(n: u8) -> Vec<u8> {
    (0..48u8).map(|i| i.wrapping_mul(37) ^ n ^ 0x80).collect()
}

/// An event of `writer` about `scope`, in `task` if it has one, with a
/// payload of noise.
fn event(
    server: &TestServer,
    writer: MachineId,
    sequence: u64,
    (task, scope): (Option<TaskId>, Option<Uuid>),
) -> WireEvent {
    let hlc = Hlc::new(u64::try_from(server.clock.now()).unwrap(), 0);
    WireEvent {
        task,
        scope,
        ..opaque(
            writer,
            sequence,
            hlc,
            &noise(u8::try_from(sequence).unwrap()),
        )
    }
}

fn push(server: &TestServer, token: &MachineToken, events: Vec<WireEvent>) {
    server
        .run(server.client().push_events(token, &EventBatch { events }))
        .unwrap();
}

fn try_push(
    server: &TestServer,
    token: &MachineToken,
    events: Vec<WireEvent>,
) -> Result<(), ErrorKind> {
    server
        .run(server.client().push_events(token, &EventBatch { events }))
        .map(drop)
        .map_err(|error| error.kind().unwrap())
}

fn pull(server: &TestServer, token: &MachineToken, removed_after: Option<u64>) -> Pulled {
    server
        .run(server.client().pull(
            token,
            &PullRequest {
                holds: Vec::<Held>::new(),
                shared_applied: None,
                removed_after,
            },
        ))
        .unwrap()
}

fn remove_scopes(server: &TestServer, token: &MachineToken, scopes: Vec<Uuid>) {
    server
        .run(server.client().remove_scopes(token, scopes))
        .unwrap();
}

#[test]
fn the_server_stores_and_returns_payloads_it_cannot_read_and_keeps_no_json_of_them() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let other = server.machine_token(ADA, machine(2));
    let sent: Vec<_> = (1..=3)
        .map(|n| {
            event(
                &server,
                machine(1),
                n,
                (Some(task(5)), Some(task(5).uuid())),
            )
        })
        .collect();

    push(&server, &ada, sent.clone());

    assert_eq!(pull(&server, &other, None).events, sent);
    let database = Connection::open(server.database()).unwrap();
    let mut statement = database.prepare("SELECT payload FROM events").unwrap();
    let payloads: Vec<String> = statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(payloads.len(), 3);
    for (payload, event) in payloads.iter().zip(&sent) {
        assert_eq!(payload, &event.payload);
        assert!(!payload.contains("group"), "{payload}");
        assert!(serde_json::from_str::<serde_json::Value>(payload).is_err());
    }
}

#[test]
fn a_payload_that_isnt_base64_and_an_event_without_a_key_are_refused() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let mut text = event(&server, machine(1), 1, (None, None));
    text.payload = r#"{"group":"task"}"#.to_owned();
    let mut keyless = event(&server, machine(1), 1, (None, None));
    keyless.key.clear();

    assert_eq!(
        try_push(&server, &ada, vec![text]),
        Err(ErrorKind::InvalidRequest)
    );
    assert_eq!(
        try_push(&server, &ada, vec![keyless]),
        Err(ErrorKind::InvalidRequest)
    );
}

#[test]
fn a_resent_event_must_match_the_whole_envelope() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let first = event(
        &server,
        machine(1),
        1,
        (Some(task(5)), Some(task(5).uuid())),
    );
    push(&server, &ada, vec![first.clone()]);

    push(&server, &ada, vec![first.clone()]);
    for changed in [
        WireEvent {
            key: "other".to_owned(),
            ..first.clone()
        },
        WireEvent {
            scope: Some(scope(9)),
            ..first.clone()
        },
        WireEvent {
            starts_task: true,
            ..first.clone()
        },
        WireEvent {
            blobs: vec![BlobHash::of(b"x")],
            ..first.clone()
        },
        WireEvent {
            payload: STANDARD.encode(b"other"),
            ..first.clone()
        },
    ] {
        assert_eq!(
            try_push(&server, &ada, vec![changed]),
            Err(ErrorKind::EventConflict)
        );
    }
}

#[test]
fn an_event_pushed_as_a_tombstone_is_kept_empty_and_its_live_original_is_no_conflict() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let other = server.machine_token(ADA, machine(2));
    let live = event(
        &server,
        machine(1),
        1,
        (Some(task(5)), Some(task(5).uuid())),
    );
    let tombstone = WireEvent {
        tombstone: true,
        payload: String::new(),
        ..live.clone()
    };

    push(&server, &ada, vec![tombstone.clone()]);
    push(&server, &ada, vec![live]);

    let pulled = pull(&server, &other, None).events;
    assert_eq!(pulled.len(), 1);
    assert!(pulled[0].tombstone && pulled[0].payload.is_empty());
    assert_eq!(pulled[0].task, tombstone.task);
}

#[test]
fn removing_a_scope_tombstones_its_events_and_the_ones_that_come_later() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let ada_b = server.machine_token(ADA, machine(2));
    let bob = server.machine_token(BOB, machine(3));
    let (project, other) = (scope(70), scope(71));
    push(
        &server,
        &ada,
        vec![
            event(&server, machine(1), 1, (None, Some(project))),
            event(&server, machine(1), 2, (None, Some(other))),
            event(
                &server,
                machine(1),
                3,
                (Some(task(5)), Some(task(5).uuid())),
            ),
        ],
    );
    // Another Account's events with the same scope are its own.
    push(
        &server,
        &bob,
        vec![event(&server, machine(3), 1, (None, Some(project)))],
    );

    remove_scopes(&server, &ada, vec![project]);

    let pulled = pull(&server, &ada_b, None);
    assert_eq!(pulled.removed, [project]);
    assert!(pulled.removed_through.is_some());
    let tombstoned: Vec<(u64, bool)> = pulled
        .events
        .iter()
        .map(|event| (event.sequence, event.tombstone && event.payload.is_empty()))
        .collect();
    assert_eq!(tombstoned, [(1, true), (2, false), (3, false)]);
    // A later event of the removed scope comes in as a tombstone, numbered.
    push(
        &server,
        &ada,
        vec![event(&server, machine(1), 4, (None, Some(project)))],
    );
    let again = pull(&server, &ada_b, pulled.removed_through);
    assert_none(&again.removed);
    let late = again
        .events
        .iter()
        .find(|event| event.sequence == 4)
        .unwrap();
    assert!(late.tombstone && late.payload.is_empty());
    // Bob's copy is untouched, and a removal repeated changes nothing.
    remove_scopes(&server, &ada, vec![project]);
    assert_none(&pull(&server, &ada_b, pulled.removed_through).removed);
    let bobs = server.machine_token(BOB, machine(4));
    assert!(!pull(&server, &bobs, None).events[0].tombstone);
}

#[test]
fn a_blob_only_a_removed_scopes_events_named_goes_with_them() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let (project, other) = (scope(70), scope(71));
    let mine = upload(&server, &ada, b"the project's file");
    let kept = upload(&server, &ada, b"another thing's file");
    let shared = upload(&server, &ada, b"both name this one");
    push(
        &server,
        &ada,
        vec![
            WireEvent {
                blobs: vec![mine, shared],
                ..event(&server, machine(1), 1, (None, Some(project)))
            },
            WireEvent {
                blobs: vec![kept, shared],
                ..event(&server, machine(1), 2, (None, Some(other)))
            },
        ],
    );

    remove_scopes(&server, &ada, vec![project]);

    assert!(!on_disk(&server, &mine));
    assert!(on_disk(&server, &kept));
    assert!(on_disk(&server, &shared));
    // A file uploaded after the removal doesn't outlive the tombstone that
    // names it.
    let late = upload(&server, &ada, b"too late");
    push(
        &server,
        &ada,
        vec![WireEvent {
            blobs: vec![late],
            ..event(&server, machine(1), 3, (None, Some(project)))
        }],
    );
    assert!(!on_disk(&server, &late));
}

#[test]
fn sharing_runs_on_the_envelope_alone() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let cy = server.machine_token(CY, machine(3));
    let (bob_id, cy_id) = (account_of(&server, &bob), account_of(&server, &cy));
    let id = task(20);
    let about = (Some(id), Some(id.uuid()));
    let sealed = vec![concierge_sync::wire::SealedKeyFor {
        account: bob_id,
        epoch: 1,
        key: "c2VhbGVk".to_owned(),
    }];
    push(
        &server,
        &ada,
        vec![
            WireEvent {
                starts_task: true,
                ..event(&server, machine(1), 1, about)
            },
            WireEvent {
                invites: Some(bob_id),
                sealed: sealed.clone(),
                ..event(&server, machine(1), 2, about)
            },
        ],
    );
    // Bob's own events reach Ada, but not his forged start or invitation.
    push(
        &server,
        &bob,
        vec![
            event(&server, machine(2), 1, about),
            WireEvent {
                starts_task: true,
                ..event(&server, machine(2), 2, about)
            },
            WireEvent {
                invites: Some(cy_id),
                ..event(&server, machine(2), 3, about)
            },
            WireEvent {
                removes: Some(account_of(&server, &ada)),
                ..event(&server, machine(2), 4, about)
            },
        ],
    );

    let theirs = pull(&server, &bob, None);
    let seen: Vec<u64> = theirs
        .shared
        .iter()
        .map(|item| item.event.sequence)
        .collect();
    assert_eq!(seen, [1, 2], "the Task's start and invitation reach Bob");
    assert_eq!(
        theirs.shared[1].event.sealed, sealed,
        "keys pass on untouched"
    );
    let adas = pull(&server, &ada, None);
    let seen: Vec<u64> = adas.shared.iter().map(|item| item.event.sequence).collect();
    assert_eq!(seen, [1], "a Collaborator can't start, invite or remove");
    let cys = pull(&server, &cy, None);
    assert!(cys.shared.is_empty(), "Bob's invitation of Cy did nothing");
}

#[test]
fn an_account_keeps_the_keys_its_first_machine_made_and_hands_them_to_the_next() {
    let server = TestServer::start();
    let sign_in = |machine: MachineId, keys: Option<serde_json::Value>| {
        server.request_code(ADA);
        let mut request = json!({
            "email": ADA,
            "code": server.code_for(ADA),
            "machine": machine.to_string(),
            "machine_name": "m",
        });
        if let Some(keys) = keys {
            request["new_account_keys"] = keys;
        }
        let answer = server.post("/v1/sign-in", &request);
        assert_eq!(answer.status, 200, "{answer:?}");
        answer.body
    };

    let first = sign_in(
        machine(1),
        Some(json!({ "wrapped_key": "d3JhcHBlZA==", "public_key": "cHVibGlj" })),
    );
    assert_eq!(first["wrapped_key"], "d3JhcHBlZA==");
    assert_eq!(first["public_key"], "cHVibGlj");
    // The Account exists, so a second sign-in's keys are not kept.
    let second = sign_in(
        machine(2),
        Some(json!({ "wrapped_key": "b3RoZXI=", "public_key": "b3RoZXI=" })),
    );
    assert_eq!(second["wrapped_key"], "d3JhcHBlZA==");
    assert_eq!(second["public_key"], "cHVibGlj");
    let token = MachineToken::new(second["token"].as_str().unwrap().to_owned());
    server
        .run(
            server
                .client()
                .replace_account_key(&token, "bmV3IGtleQ==", Some("b3RoZXI=")),
        )
        .unwrap();
    let third = sign_in(machine(3), None);
    assert_eq!(third["wrapped_key"], "bmV3IGtleQ==");
    assert_eq!(
        third["public_key"], "cHVibGlj",
        "a public key handed out stays"
    );
    // An Account made without keys has none to hand out, until a Machine
    // gives it a pair.
    server.request_code(BOB);
    let bare = server.post(
        "/v1/sign-in",
        &json!({
            "email": BOB, "code": server.code_for(BOB),
            "machine": machine(4).to_string(), "machine_name": "m",
        }),
    );
    assert!(bare.body.get("wrapped_key").is_none(), "{bare:?}");
    assert!(bare.body.get("public_key").is_none(), "{bare:?}");
    let bob = MachineToken::new(bare.body["token"].as_str().unwrap().to_owned());
    server
        .run(
            server
                .client()
                .replace_account_key(&bob, "Ym9i", Some("Ym9iIHB1YmxpYw==")),
        )
        .unwrap();
    let found = server
        .run(server.client().find_account(&token, &address(BOB)))
        .unwrap();
    assert_eq!(found.public_key.as_deref(), Some("Ym9iIHB1YmxpYw=="));
}

#[test]
fn finding_an_account_answers_its_public_key_and_a_wrapped_key_must_be_base64() {
    let server = TestServer::start();
    server.request_code(ADA);
    let answer = server.post(
        "/v1/sign-in",
        &json!({
            "email": ADA, "code": server.code_for(ADA),
            "machine": machine(1).to_string(), "machine_name": "m",
            "new_account_keys": { "wrapped_key": "d3JhcHBlZA==", "public_key": "cHVibGlj" },
        }),
    );
    let ada = MachineToken::new(answer.body["token"].as_str().unwrap().to_owned());
    let bob = server.machine_token(BOB, machine(2));

    let found = server
        .run(server.client().find_account(&bob, &address(ADA)))
        .unwrap();
    assert_eq!(found.public_key.as_deref(), Some("cHVibGlj"));
    let keyless = server
        .run(server.client().find_account(&ada, &address(BOB)))
        .unwrap();
    assert_eq!(keyless.public_key, None);
    let refused = server
        .run(
            server
                .client()
                .replace_account_key(&ada, "not base64!", None),
        )
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::InvalidRequest));
}
