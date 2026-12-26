//! The bytes the log holds for each event, pinned in `tests/fixtures/`
//! before the log's mechanics moved to `ensemblr-event` (TSC-315). Every
//! later version must read each fixture to the same event and write that
//! event back to the same bytes: Machines running older Concierges hold
//! them, sign them and compare them (ADR 0011, 0073, 0098).
//!
//! The fixtures are written once, by the ignored `write_event_fixtures`,
//! and only read after that. Never write them again to make a test pass.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use concierge_core::{MachineId, TaskId};
use concierge_event::{
    ConciergeCodec, Event, EventId, Hlc, Payload, Replicated, decode_event, encode_event, subject,
};
use ensemblr_event::{Codec as _, Recorded};

#[path = "support/every_variant.rs"]
mod every_variant;

use every_variant::every_variant;

/// The JSON of things the log holds that aren't `Event`s, by the name of
/// their fixture: tombstones, and events from a newer Concierge, of a group
/// or kind this version doesn't know, or with a value it refuses.
const NOT_EVENTS: [(&str, &str); 5] = [
    (
        "tombstone-task",
        r#"{"group":"tombstone","task":"00000000-0000-0000-0000-000000000001"}"#,
    ),
    ("tombstone-bare", r#"{"group":"tombstone"}"#),
    ("unknown-group", r#"{"group":"calendar","kind":"x"}"#),
    (
        "unknown-kind",
        r#"{"group":"task","kind":"tagged","task":"00000000-0000-0000-0000-000000000001"}"#,
    ),
    (
        "unknown-value",
        r#"{"group":"task","kind":"harness_changed","task":"00000000-0000-0000-0000-000000000001","harness":"gemini"}"#,
    ),
];

fn events_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/events")
}

fn recorded_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/recorded")
}

/// The fixture `name`, which must exist.
fn fixture(name: &str) -> String {
    let path = events_directory().join(format!("{name}.json"));
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("the fixture {} is missing: {error}", path.display()))
}

#[test]
fn every_event_reads_back_from_its_fixture_and_writes_the_same_bytes() {
    for (name, event) in every_variant() {
        let bytes = fixture(name);

        assert_eq!(
            encode_event(&event).unwrap(),
            bytes,
            "{name} is written differently"
        );
        assert_eq!(ConciergeCodec::encode(&event).unwrap(), bytes, "{name}");
        assert_eq!(
            Payload::read::<ConciergeCodec>(&bytes),
            Payload::Known(event.clone()),
            "{name}"
        );
        assert_eq!(
            decode_event(&bytes).unwrap(),
            Some(event),
            "{name} reads back differently"
        );
    }
}

#[test]
fn what_the_log_holds_that_is_no_event_keeps_its_bytes_and_reads_as_none() {
    for (name, json) in NOT_EVENTS {
        assert_eq!(fixture(name), json, "{name}");
    }
    for (name, _) in &NOT_EVENTS[..4] {
        assert_eq!(decode_event(&fixture(name)).unwrap(), None, "{name}");
    }
    assert!(decode_event(&fixture("unknown-value")).is_err());
    for (name, json) in NOT_EVENTS {
        assert_eq!(
            Payload::<Event>::read::<ConciergeCodec>(&fixture(name)),
            Payload::Unknown(json.to_owned()),
            "{name}"
        );
    }
}

#[test]
fn every_fixture_has_a_name_of_its_own_and_none_is_left_over() {
    let names: Vec<&str> = every_variant()
        .into_iter()
        .map(|(name, _)| name)
        .chain(NOT_EVENTS.iter().map(|(name, _)| *name))
        .collect();
    let unique: BTreeSet<&str> = names.iter().copied().collect();
    let on_disk: BTreeSet<String> = fs::read_dir(events_directory())
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            path.file_stem().unwrap().to_str().unwrap().to_owned()
        })
        .collect();

    assert_eq!(unique.len(), names.len(), "two fixtures share a name");
    assert_eq!(
        on_disk,
        unique
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<_>>()
    );
}

/// One event a real daemon wrote, recorded once, before the codec moved out of
/// it (phase 3): its payload, its envelope's `machine sequence hlc task` line,
/// and `{:#?}` of what it decoded to then.
struct RecordedEvent {
    name: String,
    payload: String,
    envelope: Vec<String>,
    debug: String,
}

fn recorded_events() -> Vec<RecordedEvent> {
    let directory = recorded_directory();
    let mut names: Vec<String> = fs::read_dir(&directory)
        .unwrap()
        .filter_map(|entry| {
            let path = entry.unwrap().path();
            let name = path
                .file_name()?
                .to_str()?
                .strip_suffix(".json")?
                .to_owned();
            Some(name)
        })
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let read = |extension: &str| {
                fs::read_to_string(directory.join(format!("{name}.{extension}"))).unwrap()
            };
            RecordedEvent {
                payload: read("json"),
                envelope: read("envelope")
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect(),
                debug: read("debug"),
                name,
            }
        })
        .collect()
}

#[test]
fn every_event_a_real_daemon_wrote_reads_back_the_same_and_writes_the_same_bytes() {
    let recorded = recorded_events();
    assert!(
        recorded.len() >= 5,
        "only {} recorded events",
        recorded.len()
    );
    for event in recorded {
        let name = &event.name;
        let decoded = decode_event(&event.payload);

        assert_eq!(
            format!("{decoded:#?}\n"),
            event.debug,
            "{name} reads differently"
        );
        let read = decoded.unwrap().unwrap();
        assert_eq!(encode_event(&read).unwrap(), event.payload, "{name}");
        let task = read
            .task()
            .map_or_else(|| "-".to_owned(), |task| task.to_string());
        assert_eq!(event.envelope.len(), 4, "{name}");
        assert_eq!(event.envelope[3], task, "{name} names another Task");
        let replicated = replicated(&event);
        assert_eq!(
            replicated.task.map(subject::task),
            subject::of(&read),
            "{name} is about another subject"
        );
        let shared = Recorded::from(replicated.clone());
        assert_eq!(shared.subject, ConciergeCodec::subject(&read), "{name}");
        assert_eq!(Replicated::try_from(shared).unwrap(), replicated, "{name}");
    }
}

/// `event` as it travels between Machines, from its recorded envelope.
fn replicated(event: &RecordedEvent) -> Replicated {
    let [machine, sequence, hlc, task] = event.envelope.as_slice() else {
        panic!("{} has a broken envelope", event.name);
    };
    Replicated {
        id: EventId {
            machine: machine.parse::<MachineId>().unwrap(),
            sequence: sequence.parse().unwrap(),
        },
        at: Hlc::from_packed(hlc.parse().unwrap()).unwrap(),
        task: (task != "-").then(|| task.parse::<TaskId>().unwrap()),
        payload: event.payload.clone(),
    }
}

/// Writes the fixtures into `$CONCIERGE_WRITE_FIXTURES`, an absolute
/// directory, and does nothing without it. Run once, when the fixtures were
/// first made: `CONCIERGE_WRITE_FIXTURES=$PWD/apps/concierge/crates/concierge-event/tests/fixtures/events
/// cargo nextest run -p concierge-event --run-ignored only -E 'test(write_event_fixtures)'`.
#[test]
#[ignore = "writes the fixtures, which are made once"]
fn write_event_fixtures() {
    let Some(directory) = std::env::var_os("CONCIERGE_WRITE_FIXTURES") else {
        return;
    };
    let directory = PathBuf::from(directory);
    assert!(directory.is_absolute(), "give an absolute directory");
    fs::create_dir_all(&directory).unwrap();
    for (name, event) in every_variant() {
        fs::write(
            directory.join(format!("{name}.json")),
            encode_event(&event).unwrap(),
        )
        .unwrap();
    }
    for (name, json) in NOT_EVENTS {
        fs::write(directory.join(format!("{name}.json")), json).unwrap();
    }
}
