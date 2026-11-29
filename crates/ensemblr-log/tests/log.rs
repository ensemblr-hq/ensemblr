//! The log through its public API, on databases in temporary directories,
//! in both ways a table keeps subjects: `LOG_V1`'s tagged columns and an
//! app's single column.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ensemblr_base::MachineId;
use ensemblr_event::{Clock, EventId, Hlc, Recorded, Subject, SubjectKind};
use ensemblr_log::{
    Continuity, Inserted, LOG_V1, Log, LogError, Subjects, holds, last_sequence, latest,
    machine_id, migrate, migrate_before_writing,
};
use rusqlite::Connection;
use tempfile::TempDir;
use uuid::Uuid;

const NOTE: SubjectKind = SubjectKind::new("test/note");
const BOOK: SubjectKind = SubjectKind::new("test/book");
const OWNER: SubjectKind = SubjectKind::new("test/owner");

/// A candidate must settle its rollback before applying a newer on-disk schema.
#[test]
fn a_newer_candidate_confirms_before_migrating_an_existing_store() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection, &[LOG_V1]).unwrap();
    let candidate = &[
        LOG_V1,
        "CREATE TABLE candidate_only (value INTEGER) STRICT;",
    ];

    let refused = migrate_before_writing(&mut connection, candidate, || {
        Err(std::io::Error::other("confirmation failed").into())
    });
    assert!(matches!(refused, Err(LogError::BeforeMigration(_))));
    migrate(&mut connection, &[LOG_V1]).unwrap();

    let confirmed = std::cell::Cell::new(false);
    migrate_before_writing(&mut connection, candidate, || {
        confirmed.set(true);
        Ok(())
    })
    .unwrap();
    assert!(confirmed.get());
    connection
        .execute("INSERT INTO candidate_only VALUES (42)", [])
        .unwrap();
    migrate_before_writing(&mut connection, candidate, || {
        panic!("a current schema should not ask for early confirmation");
    })
    .unwrap();
}

/// An app whose events table keeps one kind of subject in `owner`.
const SINGLE: &str = r"
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
CREATE TABLE events (
    position INTEGER PRIMARY KEY,
    machine BLOB NOT NULL,
    sequence INTEGER NOT NULL,
    hlc INTEGER NOT NULL,
    owner BLOB,
    payload TEXT NOT NULL,
    seal TEXT,
    UNIQUE (machine, sequence)
) STRICT;
CREATE INDEX events_of_owner ON events (owner, hlc, machine, sequence);
CREATE TABLE event_scopes (
    kind INTEGER NOT NULL, scope BLOB NOT NULL, hlc INTEGER NOT NULL,
    machine BLOB NOT NULL, sequence INTEGER NOT NULL, position INTEGER NOT NULL,
    PRIMARY KEY (kind, scope, hlc, machine, sequence)
) STRICT, WITHOUT ROWID;
";

/// One way an app's table keeps subjects, with the kind it keeps.
#[derive(Clone, Copy)]
struct Layout {
    migrations: &'static [&'static str],
    subjects: Subjects,
    kind: SubjectKind,
}

impl fmt::Debug for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind)
    }
}

const LAYOUTS: [Layout; 2] = [
    Layout {
        migrations: &[LOG_V1],
        subjects: Subjects::Tagged {
            known: &[NOTE, BOOK],
        },
        kind: NOTE,
    },
    Layout {
        migrations: &[SINGLE],
        subjects: Subjects::Single {
            column: "owner",
            kind: OWNER,
        },
        kind: OWNER,
    },
];

/// A clock the test sets by hand. Clones share the time.
#[derive(Debug, Clone, Default)]
struct TestClock(Arc<AtomicU64>);

impl TestClock {
    fn at(millis: u64) -> Self {
        Self(Arc::new(AtomicU64::new(millis)))
    }
}

impl Clock for TestClock {
    fn now_millis(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// A log of `layout` in a new temporary directory.
fn open(layout: Layout) -> (TempDir, Log) {
    let directory = tempfile::tempdir().unwrap();
    let log = reopen(&directory, layout);
    (directory, log)
}

fn reopen(directory: &TempDir, layout: Layout) -> Log {
    Log::open(
        directory.path().join("log.db"),
        layout.migrations,
        layout.subjects,
        TestClock::at(1_000_000),
    )
    .unwrap()
}

fn subject(kind: SubjectKind, n: u128) -> Subject {
    Subject {
        kind,
        id: Uuid::from_u128(n),
    }
}

fn machine(n: u128) -> MachineId {
    MachineId::from_uuid(Uuid::from_u128(n))
}

/// Event `sequence` of Machine `n`, about `about`, at `millis`.
fn foreign(n: u128, sequence: u64, millis: u64, about: Option<Subject>) -> Recorded<String> {
    Recorded {
        id: EventId {
            machine: machine(n),
            sequence,
        },
        at: Hlc::new(millis, 0),
        subject: about,
        payload: format!(r#"{{"from":{n},"n":{sequence}}}"#),
    }
}

fn append(log: &mut Log, about: Option<Subject>, payload: &str) -> Recorded<String> {
    log.write(|write| write.append(about, payload, None))
        .unwrap()
        .0
}

fn insert(
    log: &mut Log,
    events: &[Recorded<String>],
    continuity: Continuity,
) -> Result<Vec<Inserted>, LogError> {
    log.write(|write| {
        events
            .iter()
            .map(|event| write.insert(event, continuity))
            .collect()
    })
}

/// `PRAGMA name` on `connection`, as SQLite's value.
fn pragma(connection: &Connection, name: &str) -> String {
    connection
        .query_row(&format!("PRAGMA {name}"), [], |row| {
            row.get::<_, rusqlite::types::Value>(0)
        })
        .map(|value| format!("{value:?}"))
        .unwrap()
}

fn every_event(log: &Log) -> Vec<(String, String)> {
    log.connection()
        .prepare("SELECT hex(machine) || '#' || sequence, payload FROM events ORDER BY position")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn a_new_database_gets_the_apps_migrations_and_the_log_set_up_to_keep_every_commit() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("log.db");
    let app = "CREATE TABLE notes (id BLOB PRIMARY KEY, text TEXT NOT NULL) STRICT;";
    let mut connection = Connection::open(&path).unwrap();

    migrate(&mut connection, &[LOG_V1, app]).unwrap();

    assert_eq!(pragma(&connection, "user_version"), "Integer(2)");
    assert_eq!(pragma(&connection, "journal_mode"), r#"Text("wal")"#);
    assert_eq!(pragma(&connection, "synchronous"), "Integer(2)");
    connection
        .execute("INSERT INTO notes (id, text) VALUES (x'01', 'kept')", [])
        .unwrap();
    let later = "CREATE TABLE books (id BLOB PRIMARY KEY) STRICT;";
    migrate(&mut connection, &[LOG_V1, app, later]).unwrap();
    migrate(&mut connection, &[LOG_V1, app, later]).unwrap();
    let kept: String = connection
        .query_row("SELECT text FROM notes", [], |row| row.get(0))
        .unwrap();
    assert_eq!(kept, "kept");
    assert_eq!(pragma(&connection, "user_version"), "Integer(3)");
}

#[test]
fn a_database_from_a_newer_version_or_with_a_negative_version_is_refused() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection, &[LOG_V1, "SELECT 1;"]).unwrap();

    let newer = migrate(&mut connection, &[LOG_V1]).unwrap_err();
    connection.pragma_update(None, "user_version", -1).unwrap();
    let negative = migrate(&mut connection, &[LOG_V1]).unwrap_err();

    assert!(
        matches!(
            newer,
            LogError::NewerSchema {
                found: 2,
                supported: 1
            }
        ),
        "{newer:?}"
    );
    assert!(matches!(negative, LogError::Corrupt { .. }), "{negative:?}");
}

#[test]
fn a_database_keeps_the_machine_id_it_made_up_the_first_time() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection, &[LOG_V1]).unwrap();

    let first = machine_id(&connection).unwrap();

    assert_eq!(machine_id(&connection).unwrap(), first);
    let (directory, log) = open(LAYOUTS[0]);
    let machine = log.machine();
    drop(log);
    assert_eq!(reopen(&directory, LAYOUTS[0]).machine(), machine);
}

#[test]
fn own_events_are_numbered_without_gaps_stamped_in_order_and_stored_as_written() {
    for layout in LAYOUTS {
        let (directory, mut log) = open(layout);
        let odd = "{ \"text\" : \"caf\\u00e9\",\n\t\"new_field\": [1, 2.50, null] }";

        let first = append(&mut log, Some(subject(layout.kind, 1)), odd);
        let second = append(&mut log, None, "{}");
        drop(log);
        let mut log = reopen(&directory, layout);
        let third = append(&mut log, Some(subject(layout.kind, 1)), "[]");

        let sequences: Vec<u64> = [&first, &second, &third]
            .iter()
            .map(|event| event.id.sequence)
            .collect();
        assert_eq!(sequences, [1, 2, 3], "{layout:?}");
        assert!(first.at < second.at && second.at < third.at, "{layout:?}");
        let read = log
            .table()
            .events_after(log.connection(), log.machine(), 0, usize::MAX, usize::MAX)
            .unwrap();
        assert_eq!(read, [first, second, third], "{layout:?}");
        assert_eq!(read[0].payload, odd);
    }
}

#[test]
fn an_own_event_keeps_its_seal() {
    for layout in LAYOUTS {
        let (_directory, mut log) = open(layout);

        log.write(|write| write.append(None, "{}", Some("key:7")))
            .unwrap();

        let seal: Option<String> = log
            .connection()
            .query_row("SELECT seal FROM events", [], |row| row.get(0))
            .unwrap();
        assert_eq!(seal.as_deref(), Some("key:7"), "{layout:?}");
    }
}

#[test]
fn a_machine_out_of_numbers_writes_nothing_more() {
    for layout in LAYOUTS {
        let (directory, log) = open(layout);
        let machine = log.machine();
        log.connection()
            .execute(
                "INSERT INTO events (machine, sequence, hlc, payload) VALUES (?1, ?2, 1, '{}')",
                rusqlite::params![machine.uuid().into_bytes(), i64::MAX],
            )
            .unwrap();
        drop(log);
        let mut log = reopen(&directory, layout);

        let error = log
            .write(|write| write.append(None, "{}", None))
            .unwrap_err();

        assert!(matches!(error, LogError::SequenceExhausted), "{error:?}");
    }
}

#[test]
fn another_machines_event_is_taken_once_and_one_with_other_content_is_refused() {
    for layout in LAYOUTS {
        let (_directory, mut log) = open(layout);
        let event = foreign(9, 1, 5, Some(subject(layout.kind, 1)));

        let first = insert(&mut log, std::slice::from_ref(&event), Continuity::Unbroken).unwrap();
        let again = insert(&mut log, std::slice::from_ref(&event), Continuity::Unbroken).unwrap();
        let changed = Recorded {
            payload: r#"{"from":9,"n":1,"edited":true}"#.to_owned(),
            ..event.clone()
        };
        let conflict = insert(&mut log, &[changed], Continuity::Unbroken).unwrap_err();

        assert!(matches!(first[..], [Inserted::New(_)]), "{layout:?}");
        assert_eq!(again, [Inserted::Held], "{layout:?}");
        assert!(
            matches!(conflict, LogError::ConflictingEvent { id } if id == event.id),
            "{conflict:?}"
        );
        assert_eq!(holds(log.connection()).unwrap(), [(machine(9), 1)]);
    }
}

#[test]
fn an_event_that_skips_a_number_is_refused_unless_gaps_are_expected() {
    for layout in LAYOUTS {
        let (_directory, mut log) = open(layout);
        let batch = [foreign(9, 1, 5, None), foreign(9, 3, 6, None)];

        let refused = insert(&mut log, &batch, Continuity::Unbroken).unwrap_err();
        let nothing = holds(log.connection()).unwrap();
        let taken = insert(&mut log, &batch, Continuity::Gaps).unwrap();

        assert!(
            matches!(refused, LogError::EventOutOfSequence { expected: 2, .. }),
            "{refused:?}"
        );
        assert_eq!(nothing, [], "a refused batch stores nothing");
        assert_eq!(taken.len(), 2);
        assert_eq!(last_sequence(log.connection(), machine(9)).unwrap(), 3);
    }
}

#[test]
fn the_clock_moves_past_new_events_only() {
    for layout in LAYOUTS {
        let (_directory, mut log) = open(layout);
        let ahead = foreign(9, 1, 9_000_000, None);
        insert(&mut log, std::slice::from_ref(&ahead), Continuity::Unbroken).unwrap();
        let after = append(&mut log, None, "{}");
        let held_later = Recorded {
            at: Hlc::new(99_000_000, 0),
            ..ahead
        };

        let again = insert(&mut log, &[held_later], Continuity::Unbroken).unwrap();
        let next = append(&mut log, None, "{}");

        assert!(after.at > Hlc::new(9_000_000, 0), "{layout:?}");
        assert_eq!(
            again,
            [Inserted::Held],
            "the same payload is the same event"
        );
        assert!(next.at < Hlc::new(99_000_000, 0), "{layout:?}");
        assert_eq!(latest(log.connection()).unwrap(), next.at);
    }
}

#[test]
fn an_event_of_a_kind_this_version_doesnt_know_is_kept_byte_for_byte() {
    for layout in LAYOUTS {
        let (_directory, mut log) = open(layout);
        let unknown = Recorded {
            payload: r#"{"group":"calendar",  "kind":"booked","at":"é"}"#.to_owned(),
            ..foreign(9, 1, 5, None)
        };

        insert(
            &mut log,
            std::slice::from_ref(&unknown),
            Continuity::Unbroken,
        )
        .unwrap();

        let read = log
            .table()
            .events_after(log.connection(), machine(9), 0, usize::MAX, usize::MAX)
            .unwrap();
        assert_eq!(read, [unknown], "{layout:?}");
    }
}

#[test]
fn a_streams_events_after_a_number_fit_the_budget_but_the_first_always_goes() {
    let (_directory, mut log) = open(LAYOUTS[0]);
    let big = "x".repeat(100);
    for _ in 0..3 {
        append(&mut log, None, &format!("\"{big}\""));
    }
    let after = |after, events, bytes| {
        log.table()
            .events_after(log.connection(), log.machine(), after, events, bytes)
            .unwrap()
            .iter()
            .map(|event| event.id.sequence)
            .collect::<Vec<_>>()
    };

    assert_eq!(after(0, usize::MAX, 10), [1]);
    assert_eq!(after(0, usize::MAX, 210), [1, 2]);
    assert_eq!(after(1, 1, usize::MAX), [2]);
    assert_eq!(after(0, 0, usize::MAX), Vec::<u64>::new());
    assert_eq!(after(3, usize::MAX, usize::MAX), Vec::<u64>::new());
}

#[test]
fn a_subjects_events_and_a_kinds_read_back_in_log_order_from_a_cursor() {
    for layout in LAYOUTS {
        let (_directory, mut log) = open(layout);
        let one = subject(layout.kind, 1);
        let two = subject(layout.kind, 2);
        let late = foreign(9, 1, 5, Some(one));
        let own = [
            append(&mut log, Some(one), "1"),
            append(&mut log, Some(two), "2"),
            append(&mut log, Some(one), "3"),
            append(&mut log, None, "4"),
        ];
        insert(&mut log, std::slice::from_ref(&late), Continuity::Unbroken).unwrap();
        let (table, connection) = (log.table(), log.connection());

        let of_one = table
            .subject_events(connection, one, None, usize::MAX)
            .unwrap();
        let cursor = Some((of_one[1].at, of_one[1].id));
        let after = table
            .subject_events(connection, one, cursor, usize::MAX)
            .unwrap();
        let first = table.subject_events(connection, one, None, 1).unwrap();
        let kind = table
            .kind_events(connection, layout.kind, None, usize::MAX)
            .unwrap();
        let elsewhere = table
            .kind_events(connection, SubjectKind::new("test/other"), None, usize::MAX)
            .unwrap();

        assert_eq!(
            of_one,
            [late.clone(), own[0].clone(), own[2].clone()],
            "{layout:?}"
        );
        assert_eq!(after, [own[2].clone()], "{layout:?}");
        assert_eq!(first, std::slice::from_ref(&late), "{layout:?}");
        assert_eq!(kind, [late, own[0].clone(), own[1].clone(), own[2].clone()]);
        assert_eq!(elsewhere, [], "{layout:?}");
    }
}

#[test]
fn a_subject_the_table_has_no_place_for_is_never_written() {
    for layout in LAYOUTS {
        let (_directory, mut log) = open(layout);
        let other = subject(SubjectKind::new("test/other"), 1);

        let own = log
            .write(|write| write.append(Some(other), "{}", None))
            .unwrap_err();
        let foreign =
            insert(&mut log, &[foreign(9, 1, 5, Some(other))], Continuity::Gaps).unwrap_err();

        assert!(matches!(own, LogError::Unwritable { .. }), "{own:?}");
        assert!(
            matches!(foreign, LogError::Unwritable { .. }),
            "{foreign:?}"
        );
        assert_eq!(every_event(&log), [], "{layout:?}");
    }
}

#[test]
fn a_kind_the_tagged_table_doesnt_know_reads_as_damage() {
    let (_directory, log) = open(LAYOUTS[0]);
    log.connection()
        .execute(
            "INSERT INTO events (machine, sequence, hlc, subject_kind, subject, payload)
             VALUES (?1, 1, 1, 'test/newer', ?2, '{}')",
            rusqlite::params![
                machine(9).uuid().into_bytes(),
                Uuid::from_u128(1).into_bytes()
            ],
        )
        .unwrap();

    let error = log
        .table()
        .events_after(log.connection(), machine(9), 0, usize::MAX, usize::MAX)
        .unwrap_err();

    assert!(matches!(error, LogError::Corrupt { .. }), "{error:?}");
}

#[test]
fn a_failed_write_changes_nothing() {
    for layout in LAYOUTS {
        let (_directory, mut log) = open(layout);
        append(&mut log, None, "1");

        let failed: Result<(), LogError> = log.write(|write| {
            write.append(None, "2", None)?;
            write
                .sql()
                .execute_batch("CREATE TABLE notes (id INTEGER PRIMARY KEY);")?;
            Err(LogError::Unwritable {
                reason: "the app changed its mind".to_owned(),
            })
        });
        let after = append(&mut log, None, "3");

        assert!(failed.is_err());
        assert_eq!(after.id.sequence, 2, "{layout:?}");
        let notes: i64 = log
            .connection()
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 'notes'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(notes, 0, "{layout:?}");
    }
}
