use std::sync::Mutex;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ensemblr_base::{AccountId, MachineId};
use ensemblr_event::BlobHash;
use ensemblr_sync::wire::{App, MAX_EVENT_BLOBS, SealedKeyFor, WireEvent};
use rusqlite::{Connection, StatementStatus, params};
use uuid::Uuid;

use super::{BLOBS_OF, EVENT_BLOB_BYTES, EVENT_ROW_BYTES, Row, Stored, fit, read_shared};
use crate::store::Store;
use crate::store::schema::migrate;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn database() -> Connection {
    let mut connection = Connection::open_in_memory().unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    migrate(&mut connection).unwrap();
    connection
}

fn add_account(connection: &Connection, account: Uuid, email: &str) {
    connection
        .execute(
            "INSERT INTO accounts (id, email, created) VALUES (?1, ?2, 0)",
            params![account.to_string(), email],
        )
        .unwrap();
}

#[test]
fn removing_a_scope_gives_back_all_its_events_were_charged_but_their_rows() {
    let connection = database();
    add_account(&connection, id(1), "ada@example.com");
    let store = Store {
        connection: Mutex::new(connection),
    };
    let (ada, machine, scope) = (
        AccountId::from_uuid(id(1)),
        MachineId::from_uuid(id(2)),
        id(3),
    );
    let event = |sequence| WireEvent {
        machine,
        sequence,
        hlc: 1,
        task: None,
        scope: Some(scope),
        key: "a key".to_owned(),
        starts_task: false,
        invites: None,
        removes: None,
        sealed: vec![SealedKeyFor {
            account: ada,
            epoch: 0,
            key: STANDARD.encode(b"sealed"),
        }],
        blobs: vec![BlobHash::of(b"one"), BlobHash::of(b"two")],
        tombstone: false,
        moved_in: false,
        payload: STANDARD.encode(b"a payload"),
    };
    let one = event(1);
    let sealed = u64::try_from(serde_json::to_string(&one.sealed).unwrap().len()).unwrap();
    let (key, payload) = (5, u64::try_from(one.payload.len()).unwrap());
    let before = store.blob_usage(ada).unwrap();

    let stored = store
        .store_events(
            (ada, machine, App::Concierge),
            &[one, event(2)],
            (0, u64::MAX),
        )
        .unwrap();
    assert!(
        matches!(stored, Stored::Held { added: 2, .. }),
        "{stored:?}"
    );
    let charged = store.blob_usage(ada).unwrap() - before;
    store.remove_scopes(ada, &[scope], 0).unwrap();
    let kept = store.blob_usage(ada).unwrap() - before;

    let row = EVENT_ROW_BYTES + key;
    assert_eq!(charged, 2 * (row + payload + sealed + 2 * EVENT_BLOB_BYTES));
    assert_eq!(kept, 2 * row, "a tombstone keeps its row's charge, no more");
}

/// How many events have been read whole on `connection`: each is read with
/// the blobs it names.
fn events_read(connection: &Connection) -> i32 {
    connection
        .prepare_cached(BLOBS_OF)
        .unwrap()
        .get_status(StatementStatus::Run)
}

#[test]
fn a_shared_pull_of_many_tasks_reads_about_one_answer_of_events() {
    let connection = database();
    let (ada, bob, bobs_machine) = (id(1), id(2), id(3));
    add_account(&connection, ada, "ada@example.com");
    add_account(&connection, bob, "bob@example.com");
    let payload = STANDARD.encode([7_u8; 400]);
    for task in 0..100 {
        let task_id = id(1000 + task).to_string();
        connection
            .execute(
                "INSERT INTO shared_tasks (task, owner, since, app) VALUES (?1, ?2, 0, 'concierge')",
                params![task_id, bob.to_string()],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO collaborators (task, account, invited) VALUES (?1, ?2, 0)",
                params![task_id, ada.to_string()],
            )
            .unwrap();
        for round in 0..3 {
            let position = i64::try_from(round * 100 + task + 1).unwrap();
            connection
                .execute(
                    "INSERT INTO events (position, account, machine, sequence, hlc, task, key,
                                         payload, received)
                     VALUES (?1, ?2, ?3, ?1, 0, ?4, 'k', ?5, 0)",
                    params![
                        position,
                        bob.to_string(),
                        bobs_machine.to_string(),
                        task_id,
                        payload
                    ],
                )
                .unwrap();
        }
    }
    let before = events_read(&connection);

    let pulled = read_shared(
        &connection,
        (&ada.to_string(), App::Concierge),
        &id(4).to_string(),
        1000,
        1000,
        true,
    )
    .unwrap();

    // Two events of 400 bytes fit in 1000; the third is read and left out.
    let positions: Vec<u64> = pulled
        .events
        .iter()
        .map(|shared| shared.event.sequence)
        .collect();
    assert_eq!(positions, [1, 2]);
    assert!(pulled.more);
    assert_eq!(pulled.through, Some(2));
    let read = events_read(&connection) - before;
    assert!(read <= 3, "{read} events read for an answer of two");
}

#[test]
fn a_pull_counts_the_blobs_an_event_names_against_its_byte_budget() {
    let machine = MachineId::from_uuid(id(2));
    let blobs: Vec<BlobHash> = (0..MAX_EVENT_BLOBS)
        .map(|n| BlobHash::of(n.to_string().as_bytes()))
        .collect();
    let rows: Vec<Row> = (0..1000)
        .map(|n| Row {
            position: n,
            event: WireEvent {
                machine,
                sequence: u64::try_from(n).unwrap(),
                hlc: 1,
                task: None,
                scope: None,
                key: String::new(),
                starts_task: false,
                invites: None,
                removes: None,
                sealed: Vec::new(),
                blobs: blobs.clone(),
                tombstone: false,
                moved_in: false,
                payload: String::new(),
            },
        })
        .collect();
    let taken = fit(&rows, 1000, 8 * 1024 * 1024);
    assert!((1..=16).contains(&taken), "took {taken}");
}
