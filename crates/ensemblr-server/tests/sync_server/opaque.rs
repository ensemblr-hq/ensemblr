//! The server reads an envelope and never a payload (ADR 0098): what it
//! stores, shares, removes and frees comes from the envelope alone, over
//! payloads that are noise to it.

#![expect(
    clippy::unwrap_used,
    reason = "a request that isn't what the test expects should fail it"
)]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ensemblr_base::MachineId;
use ensemblr_event::{BlobHash, Hlc};
use ensemblr_server::Clock as _;
use ensemblr_sync::wire::{
    ErrorKind, EventBatch, Held, MachineToken, PullRequest, Pulled, Removed, WireEvent,
};
use rusqlite::Connection;
use serde_json::json;
use uuid::Uuid;

use crate::copy_support::{ADA, BOB, account_of, on_disk, task, upload};
use crate::envelope::{opaque, scope};
use crate::support::{TestServer, address, assert_none, machine};

const CY: &str = "cy@example.com";

/// A wrapped Account key, as the Machine that made the Account sends it:
/// base64 of 60 bytes.
fn wrapped(n: u8) -> String {
    STANDARD.encode([n; 60])
}

/// An Account's public key: base64 of 32 bytes.
fn public(n: u8) -> String {
    STANDARD.encode([n; 32])
}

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
    (task, scope): (Option<Uuid>, Option<Uuid>),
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
        .map(|n| event(&server, machine(1), n, (Some(task(5)), Some(task(5)))))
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
    let first = event(&server, machine(1), 1, (Some(task(5)), Some(task(5))));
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
    let live = event(&server, machine(1), 1, (Some(task(5)), Some(task(5))));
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
            event(&server, machine(1), 3, (Some(task(5)), Some(task(5)))),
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

/// `event`, as a move copies it into the Account (ADR 0133).
fn moved_in(event: WireEvent) -> WireEvent {
    WireEvent {
        moved_in: true,
        ..event
    }
}

#[test]
fn sending_a_batch_with_a_moved_in_event_again_adds_nothing_and_is_no_conflict() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let batch = vec![moved_in(event(
        &server,
        machine(1),
        1,
        (None, Some(scope(70))),
    ))];
    push(&server, &ada, batch.clone());
    push(&server, &ada, batch);
    let fresh = server.machine_token(ADA, machine(4));
    assert_eq!(pull(&server, &fresh, None).events.len(), 1);
}

#[test]
fn a_scope_moved_back_in_comes_back_and_its_removal_reaches_only_what_came_before() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let ada_b = server.machine_token(ADA, machine(2));
    let (project, kept) = (scope(70), task(5));
    push(
        &server,
        &ada,
        vec![
            event(&server, machine(1), 1, (None, Some(project))),
            WireEvent {
                starts_task: true,
                ..event(&server, machine(1), 2, (Some(kept), Some(kept)))
            },
        ],
    );
    push(
        &server,
        &ada_b,
        vec![event(&server, machine(2), 1, (None, Some(project)))],
    );
    remove_scopes(&server, &ada, vec![project, kept]);
    let before = pull(&server, &ada_b, None);

    // The move back: its copies come marked, and what follows them isn't.
    push(
        &server,
        &ada,
        vec![
            moved_in(event(&server, machine(1), 3, (None, Some(project)))),
            moved_in(event(&server, machine(1), 4, (Some(kept), Some(kept)))),
            event(&server, machine(1), 5, (None, Some(project))),
        ],
    );
    push(
        &server,
        &ada_b,
        vec![event(&server, machine(2), 2, (None, Some(project)))],
    );

    let fresh = server.machine_token(ADA, machine(4));
    let pulled = pull(&server, &fresh, None);
    let tombstoned: Vec<(MachineId, u64, bool)> = pulled
        .events
        .iter()
        .map(|event| (event.machine, event.sequence, event.tombstone))
        .collect();
    assert_eq!(
        tombstoned,
        [
            (machine(1), 1, true),
            (machine(1), 2, true),
            (machine(2), 1, true),
            (machine(1), 3, false),
            (machine(1), 4, false),
            (machine(1), 5, false),
            (machine(2), 2, false),
        ]
    );
    // Both removals now say how far they reach, for a Machine that applies
    // them only now, and the older answer listed them as reaching it all.
    let held = |machine, sequence| Held { machine, sequence };
    assert_eq!(pulled.removed, [project, kept]);
    assert_eq!(
        pulled.removals,
        [
            Removed {
                scope: project,
                through: Some(vec![held(machine(1), 1), held(machine(2), 1)]),
            },
            Removed {
                scope: kept,
                through: Some(vec![held(machine(1), 2)]),
            },
        ]
    );
    assert!(
        before
            .removals
            .iter()
            .all(|removed| removed.through.is_none())
    );
    assert_eq!(before.removals.len(), 2);

    // Moving it away again removes it again, all of it.
    remove_scopes(&server, &ada, vec![project]);
    let again = pull(&server, &ada_b, pulled.removed_through);
    assert_eq!(
        again.removals,
        [Removed {
            scope: project,
            through: None,
        }]
    );
    push(
        &server,
        &ada,
        vec![event(&server, machine(1), 6, (None, Some(project)))],
    );
    let late = pull(&server, &fresh, None);
    assert!(
        late.events
            .iter()
            .filter(|event| event.scope == Some(project))
            .all(|event| event.tombstone)
    );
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
    let about = (Some(id), Some(id));
    let sealed = vec![ensemblr_sync::wire::SealedKeyFor {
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
        Some(json!({ "wrapped_key": wrapped(1), "public_key": public(1) })),
    );
    assert_eq!(first["wrapped_key"], wrapped(1));
    assert_eq!(first["public_key"], public(1));
    // The Account exists, so a second sign-in's keys are not kept.
    let second = sign_in(
        machine(2),
        Some(json!({ "wrapped_key": wrapped(2), "public_key": public(2) })),
    );
    assert_eq!(second["wrapped_key"], wrapped(1));
    assert_eq!(second["public_key"], public(1));
    let token = MachineToken::new(second["token"].as_str().unwrap().to_owned());
    server
        .run(
            server
                .client()
                .replace_account_key(&token, &wrapped(3), Some(&public(2))),
        )
        .unwrap();
    let third = sign_in(machine(3), None);
    assert_eq!(third["wrapped_key"], wrapped(3));
    assert_eq!(
        third["public_key"],
        public(1),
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
                .replace_account_key(&bob, &wrapped(4), Some(&public(4))),
        )
        .unwrap();
    let found = server
        .run(server.client().find_account(&token, &address(BOB)))
        .unwrap();
    assert_eq!(found.public_key.as_deref(), Some(public(4).as_str()));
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
            "new_account_keys": { "wrapped_key": wrapped(1), "public_key": public(1) },
        }),
    );
    let ada = MachineToken::new(answer.body["token"].as_str().unwrap().to_owned());
    let bob = server.machine_token(BOB, machine(2));

    let found = server
        .run(server.client().find_account(&bob, &address(ADA)))
        .unwrap();
    assert_eq!(found.public_key.as_deref(), Some(public(1).as_str()));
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
    // Base64 of the wrong size is as useless to a Machine as none: a junk
    // public key could never be replaced.
    for (wrapped_key, public_key) in [("d3JhcHBlZA==", None), (&wrapped(1)[..], Some("cHVibGlj"))] {
        let refused = server
            .run(
                server
                    .client()
                    .replace_account_key(&ada, wrapped_key, public_key),
            )
            .unwrap_err();
        assert_eq!(refused.kind(), Some(ErrorKind::InvalidRequest));
    }
    server.request_code(CY);
    let junk = server.post(
        "/v1/sign-in",
        &json!({
            "email": CY, "code": server.code_for(CY),
            "machine": machine(5).to_string(), "machine_name": "m",
            "new_account_keys": { "wrapped_key": wrapped(1), "public_key": "cHVibGlj" },
        }),
    );
    assert_eq!(junk.status, 400, "{junk:?}");
}

#[test]
fn an_envelope_over_a_limit_is_refused_with_its_own_kind_and_nothing_of_it_is_kept() {
    use ensemblr_sync::wire::{
        MAX_BATCH_BLOBS, MAX_EVENT_BLOBS, MAX_KEY_BYTES, MAX_SEALED_KEY_BYTES, MAX_SEALED_KEYS,
        SealedKeyFor,
    };

    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let other = server.machine_token(ADA, machine(2));
    let account = account_of(&server, &ada);
    let sealed = |key: String| SealedKeyFor {
        account,
        epoch: 0,
        key,
    };
    let blobs = |count: usize| -> Vec<BlobHash> {
        (0..count).map(|n| BlobHash::of(&n.to_be_bytes())).collect()
    };
    let one = |change: &dyn Fn(&mut WireEvent)| {
        let mut sent = event(&server, machine(1), 1, (None, None));
        change(&mut sent);
        try_push(&server, &ada, vec![sent])
    };
    let too_large = Err(ErrorKind::EnvelopeTooLarge);

    assert_eq!(one(&|e| e.key = "k".repeat(MAX_KEY_BYTES + 1)), too_large);
    assert_eq!(
        one(&|e| e.sealed = vec![sealed(public(1)); MAX_SEALED_KEYS + 1]),
        too_large
    );
    assert_eq!(
        one(&|e| e.sealed = vec![sealed(STANDARD.encode(vec![1u8; MAX_SEALED_KEY_BYTES]))]),
        too_large
    );
    assert_eq!(one(&|e| e.blobs = blobs(MAX_EVENT_BLOBS + 1)), too_large);
    // A sealed key the server can't hand on as base64 is a bad request.
    assert_eq!(
        one(&|e| e.sealed = vec![sealed("not base64!".to_owned())]),
        Err(ErrorKind::InvalidRequest)
    );
    // Many events that each stay in bounds still name too many blobs together.
    let batch: Vec<_> = (1..=u64::try_from(MAX_BATCH_BLOBS / MAX_EVENT_BLOBS + 1).unwrap())
        .map(|n| {
            let mut sent = event(&server, machine(1), n, (None, None));
            sent.blobs = blobs(MAX_EVENT_BLOBS);
            sent
        })
        .collect();
    assert_eq!(try_push(&server, &ada, batch), too_large);
    assert_none(&pull(&server, &other, None).events);

    // What is at the limits goes in.
    assert_eq!(
        one(&|e| {
            e.key = "k".repeat(MAX_KEY_BYTES);
            e.sealed = vec![sealed(public(1)); MAX_SEALED_KEYS];
            e.blobs = blobs(MAX_EVENT_BLOBS);
        }),
        Ok(())
    );
}

#[test]
fn removals_take_a_thousand_scopes_a_request_and_a_few_requests_an_hour() {
    use ensemblr_sync::wire::MAX_REMOVED_SCOPES;

    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let scopes =
        |count: usize| -> Vec<Uuid> { (1..=u128::try_from(count).unwrap()).map(scope).collect() };

    let over = server.post_as(
        "/v1/removals",
        ada.as_str(),
        &json!({ "scopes": scopes(MAX_REMOVED_SCOPES + 1) }),
    );
    assert_eq!(over.status, 400, "{over:?}");
    // The client splits a long list into requests the server takes: two.
    remove_scopes(&server, &ada, scopes(MAX_REMOVED_SCOPES + 1));
    // Sixty in a quarter of an hour, then the rest wait.
    for _ in 0..58 {
        remove_scopes(&server, &ada, scopes(1));
    }
    let slowed = server
        .run(server.client().remove_scopes(&ada, scopes(1)))
        .unwrap_err();
    assert_eq!(slowed.kind(), Some(ErrorKind::RateLimited));
    // The window is per Machine, and it passes.
    remove_scopes(&server, &bob, scopes(1));
    server.clock.advance(std::time::Duration::from_mins(15));
    remove_scopes(&server, &ada, scopes(1));
}
