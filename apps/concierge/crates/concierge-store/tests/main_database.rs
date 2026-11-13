//! A database written by Concierge's `master` (commit b4ff6402), pinned in
//! `tests/fixtures/main.db` before the log moved to `ensemblr-log`
//! (TSC-315). Machines keep their database across updates, and a `master`
//! build must still open one this branch opened, so this branch must open
//! it with every table, row and byte as it was, read it as `master` did,
//! fold it into the same projections and go on writing to it.
//!
//! `main.json` is what `master` read from the file: its schema, every row
//! of every table, the same after `master` replayed the whole log, and
//! `holds()` and `own_events_after(0, …)`. The ignored
//! `record_main_database` wrote both, run from a copy of `master`; never
//! run it again to make this test pass.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;
#[path = "../../concierge-event/tests/support/every_variant.rs"]
mod every_variant;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use concierge_core::{AccountId, MachineId};
use concierge_event::{EventId, Hlc, ProjectEvent, Replicated, TaskEvent, encode_event};
use concierge_store::{SealedKey, Store};
use rusqlite::Connection;
use rusqlite::types::ValueRef;
use serde_json::{Value as Json, json};
use uuid::Uuid;

use common::{TestClock, deliver, name, project_id, store_at, task, task_id};
use every_variant::every_variant;

/// The Task `record_main_database` removed for good, whose events are
/// tombstones in the file.
const REMOVED: u128 = 3;

/// A payload of a kind no Concierge knows yet.
const UNKNOWN_KIND: &str =
    r#"{"group":"task","kind":"tagged","task":"00000000-0000-0000-0000-000000000001"}"#;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Another Machine's event: the first of `machine`'s, at `millis`.
fn foreign(machine: u128, millis: u64, payload: &str) -> Replicated {
    Replicated {
        id: EventId {
            machine: MachineId::from_uuid(Uuid::from_u128(machine)),
            sequence: 1,
        },
        at: Hlc::new(millis, 0),
        task: Some(task_id(1)),
        payload: payload.to_owned(),
    }
}

/// `value` as JSON: a blob as `x'<hex>'`.
fn cell(value: ValueRef<'_>) -> Json {
    match value {
        ValueRef::Null => Json::Null,
        ValueRef::Integer(number) => json!(number),
        ValueRef::Real(number) => json!(number),
        ValueRef::Text(text) => json!(String::from_utf8(text.to_vec()).unwrap()),
        ValueRef::Blob(bytes) => {
            let mut hex = String::from("x'");
            for byte in bytes {
                write!(hex, "{byte:02x}").unwrap();
            }
            hex.push('\'');
            json!(hex)
        }
    }
}

/// The rows `sql` selects, sorted.
fn rows(connection: &Connection, sql: &str) -> Vec<Json> {
    let mut statement = connection.prepare(sql).unwrap();
    let columns = statement.column_count();
    let mut rows: Vec<Json> = statement
        .query_map([], |row| {
            Ok(Json::Array(
                (0..columns)
                    .map(|i| cell(row.get_ref(i).unwrap()))
                    .collect(),
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    rows.sort_by_key(ToString::to_string);
    rows
}

/// What the file holds: its schema version, its schema, and every row of
/// every table but the search index's own.
fn file(connection: &Connection) -> Json {
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    let names: Vec<String> = connection
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table'
             AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'search_%' ORDER BY name",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let tables: BTreeMap<String, Vec<Json>> = names
        .into_iter()
        .map(|name| {
            let sql = if name == "search" {
                "SELECT rowid, * FROM search".to_owned()
            } else {
                format!("SELECT * FROM \"{name}\"")
            };
            let rows = rows(connection, &sql);
            (name, rows)
        })
        .collect();
    json!({
        "user_version": version,
        "schema": rows(connection, "SELECT type, name, tbl_name, sql FROM sqlite_master"),
        "tables": tables,
    })
}

/// The fold version the file's projections were built at.
fn fold_version(connection: &Connection) -> String {
    connection
        .query_row(
            "SELECT value FROM meta WHERE key = 'projections'",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

/// The fold version `file` records, if it records one.
fn fold_of(file: &Json) -> Option<&str> {
    file["tables"]["meta"]
        .as_array()?
        .iter()
        .find(|row| row[0] == "projections")?[1]
        .as_str()
}

/// `file` with its projections recorded as built at fold `version`.
fn folded_at(file: Json, version: &str) -> Json {
    let mut file = file;
    if let Some(rows) = file["tables"]["meta"].as_array_mut() {
        rows.iter_mut()
            .filter(|row| row[0] == "projections")
            .for_each(|row| row[1] = json!(version));
    }
    file
}

/// What `store` tells another Machine it holds and would send.
fn replication(store: &Store) -> Json {
    let holds: Vec<Json> = store
        .holds()
        .unwrap()
        .into_iter()
        .map(|(machine, sequence)| json!([machine.to_string(), sequence]))
        .collect();
    let own: Vec<Json> = store
        .own_events_after(0, usize::MAX, usize::MAX)
        .unwrap()
        .into_iter()
        .map(|event| {
            json!([
                event.id.machine.to_string(),
                event.id.sequence,
                event.at.to_packed(),
                event.task.map(|task| task.to_string()),
                event.payload,
            ])
        })
        .collect();
    json!({ "holds": holds, "own_events": own })
}

#[test]
fn a_database_main_wrote_opens_unchanged_replays_the_same_and_keeps_working() {
    let expected: Json =
        serde_json::from_str(&fs::read_to_string(fixtures().join("main.json")).unwrap()).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("concierge.db");
    fs::copy(fixtures().join("main.db"), &path).unwrap();
    let as_written = file(&Connection::open(&path).unwrap());
    assert_eq!(
        as_written, expected["file"],
        "main.db isn't what main wrote"
    );

    let mut store = Store::open_with_clock(&path, TestClock::at(1_800_000_000_000)).unwrap();
    let reading = Connection::open(&path).unwrap();
    // This version folds differently from main's (FOLD_VERSION moved on),
    // so opening refolds the projections from the untouched log: the file
    // is then main's own full replay, built at this version.
    let fold = fold_version(&reading);
    assert_ne!(
        Some(fold.as_str()),
        fold_of(&as_written),
        "the fold version moved on"
    );
    let replayed = folded_at(expected["rebuilt"].clone(), &fold);
    assert_eq!(
        file(&reading),
        replayed,
        "opening changed more than the projections"
    );
    assert_eq!(replication(&store), expected["replication"]);
    store.rebuild_projections().unwrap();
    assert_eq!(
        file(&reading),
        replayed,
        "replaying folds differently from main"
    );

    let last = store.last_own_sequence();
    let renamed = store
        .append(
            TaskEvent::Renamed {
                task: task_id(1),
                title: name("Renamed after the update"),
            }
            .into(),
        )
        .unwrap();
    assert_eq!(renamed.id.machine, store.machine());
    assert_eq!(renamed.id.sequence, last + 1);
    let ingested = store
        .ingest(vec![foreign(0x800, 1_750_000_000_000, UNKNOWN_KIND)])
        .unwrap();
    assert_eq!(ingested.added, 1);

    let now = replication(&store);
    let old_holds = expected["replication"]["holds"].as_array().unwrap();
    let new_holds = now["holds"].as_array().unwrap();
    for held in old_holds {
        let machine = &held[0];
        let still = new_holds.iter().find(|new| &new[0] == machine).unwrap();
        assert!(
            still[1].as_u64() >= held[1].as_u64(),
            "{machine} lost events"
        );
    }
    let old_own = expected["replication"]["own_events"].as_array().unwrap();
    let new_own = now["own_events"].as_array().unwrap();
    assert_eq!(&new_own[..old_own.len()], old_own.as_slice());
    assert_eq!(new_own.len(), old_own.len() + 1);
    assert_eq!(
        new_own[old_own.len()][4],
        json!(encode_event(&renamed.event).unwrap())
    );
}

/// The fixtures of event kinds `main` didn't have yet, so never wrote.
const NEWER_THAN_MAIN: [&str; 3] = [
    "project-ensemblr-projects-set",
    "project-ensemblr-projects-set-empty",
    "task-ensemblr-projects-set",
];

#[test]
fn main_wrote_every_event_as_this_version_writes_it() {
    let expected: Json =
        serde_json::from_str(&fs::read_to_string(fixtures().join("main.json")).unwrap()).unwrap();
    let payloads: Vec<&str> = expected["file"]["tables"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row[5].as_str().unwrap())
        .collect();

    for (fixture, event) in every_variant() {
        if event.task() == Some(task_id(REMOVED)) {
            continue;
        }
        let payload = encode_event(&event).unwrap();
        if NEWER_THAN_MAIN.contains(&fixture) {
            assert!(!payloads.contains(&payload.as_str()), "{fixture}");
            continue;
        }
        assert!(
            payloads.contains(&payload.as_str()),
            "main wrote {fixture} otherwise"
        );
    }
}

/// Writes `main.db` and `main.json` into `$CONCIERGE_WRITE_FIXTURES`, an
/// absolute directory, and does nothing without it. Run once, from a copy
/// of `master` with this file and `concierge-event`'s
/// `tests/support/every_variant.rs` copied in:
/// `CONCIERGE_WRITE_FIXTURES=<dir> cargo nextest run -p concierge-store
/// --run-ignored only -E 'test(record_main_database)'`.
#[test]
#[ignore = "writes the fixtures, which are made once, from master"]
fn record_main_database() {
    let Some(out) = std::env::var_os("CONCIERGE_WRITE_FIXTURES") else {
        return;
    };
    let out = PathBuf::from(out);
    assert!(out.is_absolute(), "give an absolute directory");
    fs::create_dir_all(&out).unwrap();

    let (directory, mut a, _) = store_at(1_700_000_000_000);
    // B's clock is behind A's, so what it says about A's Task and Project
    // arrives late there and rebuilds them.
    let (_b, mut b, _) = store_at(1_600_000_000_000);
    a.append_all(every_variant().into_iter().map(|(_, event)| event))
        .unwrap();
    b.append_all([
        TaskEvent::Renamed {
            task: task_id(1),
            title: name("Named on B"),
        }
        .into(),
        ProjectEvent::Placed {
            project: project_id(1),
            rank: 9,
        }
        .into(),
        TaskEvent::Created(task(0x51)).into(),
    ])
    .unwrap();
    let delivered = deliver(&b, &mut a);
    assert!(delivered.rebuilds > 0, "nothing arrived late");
    a.ingest(vec![foreign(0x700, 1_650_000_000_000, UNKNOWN_KIND)])
        .unwrap();
    a.append_sealed(
        TaskEvent::CollaboratorInvited {
            task: task_id(1),
            account: AccountId::from_uuid(Uuid::from_u128(0x501)),
            email: concierge_core::EmailAddress::parse("bo@example.com").unwrap(),
            public_key: Some("cHVibGljIGtleQ==".to_owned()),
        }
        .into(),
        &[SealedKey {
            account: AccountId::from_uuid(Uuid::from_u128(0x501)),
            epoch: 1,
            key: "c2VhbGVkIGtleQ==".to_owned(),
        }],
    )
    .unwrap();
    a.remove_task(task_id(REMOVED)).unwrap();
    let replication = replication(&a);
    drop(a);
    drop(b);

    let database = out.join("main.db");
    let _ = fs::remove_file(&database);
    Connection::open(directory.path().join("concierge.db"))
        .unwrap()
        .execute("VACUUM INTO ?1", [database.to_str().unwrap()])
        .unwrap();
    // What main's full replay of the file folds it into. Events removed
    // for good keep their filing until then.
    let replayed = tempfile::tempdir().unwrap();
    let copy = replayed.path().join("concierge.db");
    fs::copy(&database, &copy).unwrap();
    let mut store = Store::open(&copy).unwrap();
    store.rebuild_projections().unwrap();
    drop(store);
    let written = json!({
        "file": file(&Connection::open(&database).unwrap()),
        "rebuilt": file(&Connection::open(&copy).unwrap()),
        "replication": replication,
    });
    fs::write(
        out.join("main.json"),
        serde_json::to_string_pretty(&written).unwrap() + "\n",
    )
    .unwrap();
}
