//! The replicated log: pushing a Machine's events, pulling the others', and
//! what the server refuses (ADR 0073). Everything goes through the
//! daemon's client.

#![expect(
    clippy::unwrap_used,
    reason = "a request that isn't what the test expects should fail it"
)]

use std::collections::HashMap;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ensemblr_base::MachineId;
use ensemblr_event::Hlc;
use ensemblr_server::{ByteSize, Clock as _};
use ensemblr_sync::wire::{
    ErrorKind, EventBatch, EventsStored, Held, MAX_PULL_EVENTS, MachineToken, PullRequest, Pulled,
    WireEvent,
};
use serde_json::json;
use uuid::Uuid;

use crate::envelope::opaque;
use crate::support::{PUSH_INTERVAL, TestServer, assert_none, machine};

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";

/// Event `sequence` of `machine`, stamped `ahead` after the server's clock.
fn event_at(
    server: &TestServer,
    machine: MachineId,
    sequence: u64,
    payload: &str,
    ahead: Duration,
) -> WireEvent {
    let wall =
        u64::try_from(server.clock.now()).unwrap() + u64::try_from(ahead.as_millis()).unwrap();
    opaque(machine, sequence, Hlc::new(wall, 0), payload.as_bytes())
}

fn event(server: &TestServer, machine: MachineId, sequence: u64) -> WireEvent {
    event_at(
        server,
        machine,
        sequence,
        &format!(r#"{{"kind":"note","n":{sequence}}}"#),
        Duration::ZERO,
    )
}

fn events(
    server: &TestServer,
    machine: MachineId,
    sequences: std::ops::RangeInclusive<u64>,
) -> Vec<WireEvent> {
    sequences
        .map(|sequence| event(server, machine, sequence))
        .collect()
}

fn push(
    server: &TestServer,
    token: &MachineToken,
    events: Vec<WireEvent>,
) -> Result<EventsStored, ensemblr_sync::client::SyncError> {
    server.run(server.client().push_events(token, &EventBatch { events }))
}

fn pull(server: &TestServer, token: &MachineToken, holds: &[(MachineId, u64)]) -> Pulled {
    let holds = holds
        .iter()
        .map(|(machine, sequence)| Held {
            machine: *machine,
            sequence: *sequence,
        })
        .collect();
    server
        .run(server.client().pull(
            token,
            &PullRequest {
                holds,
                shared_applied: None,
                removed_after: None,
            },
        ))
        .unwrap()
}

fn sequences(pulled: &Pulled, machine: MachineId) -> Vec<u64> {
    pulled
        .events
        .iter()
        .filter(|event| event.machine == machine)
        .map(|event| event.sequence)
        .collect()
}

#[test]
fn a_machines_events_are_pulled_by_the_other_with_their_payload_untouched() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let task = Uuid::from_u128(9);
    let mut sent = events(&server, machine(1), 1..=3);
    sent[1].task = Some(task);
    sent[2].payload = STANDARD.encode(r#"{"group":"task",  "kind":"x"}"#);

    let stored = push(&server, &ada, sent.clone()).unwrap();

    assert_eq!(stored, EventsStored { held: 3 });
    let pulled = pull(&server, &bob, &[]);
    assert_eq!(pulled.events, sent);
    assert!(!pulled.more);
    assert_eq!(pulled.yours, 0);
}

#[test]
fn a_pull_answers_how_far_the_server_holds_the_askers_own_events() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    push(&server, &ada, events(&server, machine(1), 1..=2)).unwrap();
    push(&server, &bob, events(&server, machine(2), 1..=4)).unwrap();

    let pulled = pull(&server, &bob, &[]);

    assert_eq!(pulled.yours, 4);
    assert_eq!(sequences(&pulled, machine(1)), [1, 2]);
    assert!(sequences(&pulled, machine(2)).is_empty(), "never its own");
    assert_eq!(pull(&server, &ada, &[]).yours, 2);
}

#[test]
fn a_pull_leaves_out_what_the_machine_says_it_holds() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let cy = server.machine_token(ADA, machine(3));
    push(&server, &ada, events(&server, machine(1), 1..=5)).unwrap();
    push(&server, &cy, events(&server, machine(3), 1..=2)).unwrap();

    let pulled = pull(&server, &bob, &[(machine(1), 3), (machine(3), 2)]);

    assert_eq!(sequences(&pulled, machine(1)), [4, 5]);
    assert_none(&sequences(&pulled, machine(3)));
}

#[test]
fn a_long_log_comes_down_in_pages_each_machines_events_unbroken() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let cy = server.machine_token(ADA, machine(3));
    // Ada writes, then Cy, then Ada again, so a page boundary falls inside
    // Ada's second run.
    push(&server, &ada, events(&server, machine(1), 1..=600)).unwrap();
    push(&server, &cy, events(&server, machine(3), 1..=300)).unwrap();
    push(&server, &ada, events(&server, machine(1), 601..=1200)).unwrap();

    let mut held: HashMap<MachineId, u64> = HashMap::new();
    let mut pages = Vec::new();
    loop {
        let holds: Vec<_> = held.iter().map(|(machine, n)| (*machine, *n)).collect();
        let page = pull(&server, &bob, &holds);
        for event in &page.events {
            let next = held.entry(event.machine).or_default();
            assert_eq!(
                event.sequence,
                *next + 1,
                "a run of {} broke",
                event.machine
            );
            *next = event.sequence;
        }
        pages.push(page.events.len());
        if !page.more {
            break;
        }
        assert!(pages.len() < 10, "the pull never ends");
    }

    assert_eq!(pages, [MAX_PULL_EVENTS, 500]);
    assert_eq!(held[&machine(1)], 1200);
    assert_eq!(held[&machine(3)], 300);
}

#[test]
fn a_batch_sent_again_is_held_once() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let first = events(&server, machine(1), 1..=2);
    push(&server, &ada, first.clone()).unwrap();

    assert_eq!(
        push(&server, &ada, first).unwrap(),
        EventsStored { held: 2 }
    );
    let overlapping = events(&server, machine(1), 2..=3);
    assert_eq!(
        push(&server, &ada, overlapping).unwrap(),
        EventsStored { held: 3 }
    );
    assert_eq!(
        push(&server, &ada, Vec::new()).unwrap(),
        EventsStored { held: 3 }
    );
    assert_eq!(sequences(&pull(&server, &bob, &[]), machine(1)), [1, 2, 3]);
}

#[test]
fn an_event_held_with_other_contents_is_a_conflict_and_the_batch_is_dropped() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    push(&server, &ada, events(&server, machine(1), 1..=2)).unwrap();
    let mut batch = events(&server, machine(1), 2..=4);
    batch[0].payload = STANDARD.encode(r#"{"kind":"another"}"#);

    let error = push(&server, &ada, batch).unwrap_err();

    assert_eq!(error.kind(), Some(ErrorKind::EventConflict));
    assert_eq!(sequences(&pull(&server, &bob, &[]), machine(1)), [1, 2]);
}

#[test]
fn a_batch_that_skips_events_is_a_gap_that_names_the_one_expected() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));

    let first = push(&server, &ada, events(&server, machine(1), 2..=3)).unwrap_err();
    assert_eq!(first.kind(), Some(ErrorKind::EventGap));
    assert!(first.to_string().contains("event 1"), "{first}");

    push(&server, &ada, events(&server, machine(1), 1..=1)).unwrap();
    let later = push(&server, &ada, events(&server, machine(1), 3..=3)).unwrap_err();
    assert_eq!(later.kind(), Some(ErrorKind::EventGap));
    assert!(later.to_string().contains("event 2"), "{later}");

    let in_the_middle = push(
        &server,
        &ada,
        events(&server, machine(1), 2..=2)
            .into_iter()
            .chain(events(&server, machine(1), 4..=4))
            .collect(),
    )
    .unwrap_err();
    assert_eq!(in_the_middle.kind(), Some(ErrorKind::EventGap));
    assert_eq!(
        sequences(&pull(&server, &bob, &[]), machine(1)),
        [1],
        "all or nothing"
    );
}

#[test]
fn an_event_stamped_too_far_ahead_refuses_the_whole_batch_until_the_clock_catches_up() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    let mut batch = events(&server, machine(1), 1..=2);
    batch[1] = event_at(&server, machine(1), 2, "{}", Duration::from_secs(90));

    let error = push(&server, &ada, batch.clone()).unwrap_err();

    assert_eq!(error.kind(), Some(ErrorKind::ClockAhead));
    assert!(error.to_string().contains("90 seconds ahead"), "{error}");
    assert!(
        pull(&server, &bob, &[]).events.is_empty(),
        "nothing was kept"
    );
    server.clock.advance(Duration::from_secs(40));
    // Fifty seconds ahead now, which is allowed.
    assert_eq!(
        push(&server, &ada, batch).unwrap(),
        EventsStored { held: 2 }
    );
}

#[test]
fn an_event_a_minute_ahead_is_still_taken() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let just = vec![event_at(
        &server,
        machine(1),
        1,
        "{}",
        Duration::from_secs(59),
    )];
    assert_eq!(push(&server, &ada, just).unwrap(), EventsStored { held: 1 });
    let over = vec![event_at(
        &server,
        machine(1),
        2,
        "{}",
        Duration::from_secs(61),
    )];
    assert_eq!(
        push(&server, &ada, over).unwrap_err().kind(),
        Some(ErrorKind::ClockAhead)
    );
}

#[test]
fn a_machine_pushes_only_its_own_events_numbered_from_one() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    server.machine_token(ADA, machine(2));

    for batch in [
        events(&server, machine(2), 1..=1),
        vec![event(&server, machine(1), 0)],
    ] {
        let error = push(&server, &ada, batch).unwrap_err();
        assert_eq!(error.kind(), Some(ErrorKind::InvalidRequest), "{error}");
    }
    let mut negative = event(&server, machine(1), 1);
    negative.hlc = -1;
    let error = push(&server, &ada, vec![negative]).unwrap_err();
    assert_eq!(error.kind(), Some(ErrorKind::InvalidRequest));
}

#[test]
fn another_accounts_events_are_never_seen() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    push(&server, &ada, events(&server, machine(1), 1..=2)).unwrap();
    push(&server, &bob, events(&server, machine(2), 1..=1)).unwrap();

    let seen = pull(&server, &bob, &[]);
    assert_none(&seen.events);
    assert_eq!(seen.yours, 1);
    let named = pull(&server, &bob, &[(machine(1), 0)]);
    assert_none(&named.events);
}

#[test]
fn a_signed_out_machines_events_stay_for_the_others() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(ADA, machine(2));
    push(&server, &ada, events(&server, machine(1), 1..=2)).unwrap();

    server
        .run(server.client().sign_out_machine(&bob, machine(1)))
        .unwrap();

    assert_eq!(sequences(&pull(&server, &bob, &[]), machine(1)), [1, 2]);
}

#[test]
fn the_others_hear_of_new_events_on_their_push_sockets() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.sign_in(ADA, machine(2));
    let outsider = server.sign_in(BOB, machine(3));
    let mut socket = server.connect_push(&bob).unwrap();
    let mut outside = server.connect_push(&outsider).unwrap();

    push(&server, &ada, events(&server, machine(1), 1..=1)).unwrap();

    assert_eq!(
        server.next_push(&mut socket),
        Some(json!({ "type": "events" }))
    );
    // Nothing is pushed to another Account: the next thing its socket hears
    // is its own Machine being signed out.
    let outsider_machine = MachineToken::new(outsider);
    server
        .run(
            server
                .client()
                .sign_out_machine(&outsider_machine, machine(3)),
        )
        .unwrap();
    assert_eq!(
        server.next_push(&mut outside),
        Some(json!({ "type": "signed_out" }))
    );
}

#[test]
fn an_event_twice_in_a_batch_or_out_of_order_is_refused_with_the_reason() {
    let server = TestServer::start();
    let ada = server.machine_token(ADA, machine(1));
    let mut twice = events(&server, machine(1), 1..=2);
    twice.push(event(&server, machine(1), 2));
    let mut backwards = events(&server, machine(1), 1..=3);
    backwards.swap(1, 2);

    let first = push(&server, &ada, twice).unwrap_err();
    let second = push(&server, &ada, backwards).unwrap_err();

    assert_eq!(first.kind(), Some(ErrorKind::InvalidRequest));
    assert!(
        first.to_string().contains("event 2 is in the batch twice"),
        "{first}"
    );
    assert_eq!(second.kind(), Some(ErrorKind::InvalidRequest));
    assert!(second.to_string().contains("sequence order"), "{second}");
}

/// A batch of `count` events of `machine` from `first` on, each with
/// `bytes` of payload.
fn heavy_batch(
    server: &TestServer,
    machine: MachineId,
    (first, count): (u64, u64),
    bytes: usize,
) -> EventBatch {
    let hlc = Hlc::new(u64::try_from(server.clock.now()).unwrap(), 0);
    EventBatch {
        events: (first..first + count)
            .map(|sequence| opaque(machine, sequence, hlc, &vec![7_u8; bytes]))
            .collect(),
    }
}

#[test]
fn events_count_against_the_accounts_limit_and_a_batch_over_it_is_refused_whole() {
    let server = TestServer::start_with(|config| config.limits.account = ByteSize::mebibytes(1));
    let ada = server.machine_token(ADA, machine(1));
    let bob = server.machine_token(BOB, machine(2));
    let client = server.client();
    let quarter = 256 * 1024;

    let refused = server
        .run(client.push_events(&ada, &heavy_batch(&server, machine(1), (1, 8), quarter)))
        .unwrap_err();
    assert_eq!(refused.kind(), Some(ErrorKind::AccountFull), "{refused}");
    // Nothing of the refused batch is held: the first event fits on its own.
    let stored = server
        .run(client.push_events(&ada, &heavy_batch(&server, machine(1), (1, 1), quarter)))
        .unwrap();
    assert_eq!(stored.held, 1);
    let full = server
        .run(client.push_events(&ada, &heavy_batch(&server, machine(1), (2, 3), quarter)))
        .unwrap_err();
    assert_eq!(full.kind(), Some(ErrorKind::AccountFull), "{full}");
    // Bob's Account keeps its own room.
    let bobs = server
        .run(client.push_events(&bob, &heavy_batch(&server, machine(2), (1, 2), quarter)))
        .unwrap();
    assert_eq!(bobs.held, 2);
}

#[test]
fn events_with_empty_payloads_still_fill_the_account_until_it_is_full() {
    let server =
        TestServer::start_with(|config| config.limits.account = ByteSize::bytes(64 * 1024));
    let ada = server.machine_token(ADA, machine(1));
    let client = server.client();

    // Each event's row costs something, so a full Account refuses them
    // long before a thousand batches of a hundred.
    let refused = (0..1000_u64)
        .find_map(|batch| {
            let empty = heavy_batch(&server, machine(1), (batch * 100 + 1, 100), 0);
            server.run(client.push_events(&ada, &empty)).err()
        })
        .unwrap();

    assert_eq!(refused.kind(), Some(ErrorKind::AccountFull), "{refused}");
}

#[test]
fn a_push_socket_that_reads_nothing_is_closed_however_much_is_pushed() {
    let server = TestServer::start();
    let token = server.sign_in(ADA, machine(1));
    let mut socket = server.connect_push_raw(&token).unwrap();
    server.push_events_to(machine(1), 100_000);
    // Nothing reads the socket for a few push intervals: a send that can't
    // finish gives up, and the server closes the socket.
    std::thread::sleep(PUSH_INTERVAL * 5);
    let read = server.drain_raw(&mut socket);
    assert!(
        read < 100_000,
        "the socket closed before it had them all: {read}"
    );
}

#[test]
fn removing_a_scope_for_good_frees_what_its_events_took_of_the_limit() {
    let server = TestServer::start_with(|config| config.limits.account = ByteSize::mebibytes(1));
    let ada = server.machine_token(ADA, machine(1));
    let client = server.client();
    let scope = Uuid::from_u128(77);
    let mut scoped = heavy_batch(&server, machine(1), (1, 2), 256 * 1024);
    for event in &mut scoped.events {
        event.scope = Some(scope);
    }
    server.run(client.push_events(&ada, &scoped)).unwrap();
    let third = heavy_batch(&server, machine(1), (3, 2), 256 * 1024);
    let full = server.run(client.push_events(&ada, &third)).unwrap_err();
    assert_eq!(full.kind(), Some(ErrorKind::AccountFull), "{full}");

    server.run(client.remove_scopes(&ada, vec![scope])).unwrap();
    let stored = server.run(client.push_events(&ada, &third)).unwrap();
    assert_eq!(stored.held, 4);
}
