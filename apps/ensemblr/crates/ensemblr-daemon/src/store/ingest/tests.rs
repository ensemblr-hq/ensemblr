use ensemblr_base::MachineId;
use ensemblr_core::events;
use ensemblr_event::{EventId, Hlc, Recorded, Subject};
use uuid::Uuid;

use crate::store::Store;

fn other(sequence: u64, payload: &str) -> Recorded<String> {
    Recorded {
        id: EventId {
            machine: MachineId::from_uuid(Uuid::from_u128(7)),
            sequence,
        },
        at: Hlc::new(1_760_000_000_000 + sequence, 0),
        subject: Some(Subject {
            kind: events::WORKSPACE,
            id: Uuid::from_u128(9),
        }),
        payload: payload.to_owned(),
    }
}

#[test]
fn another_machines_events_go_in_once_and_say_what_they_touched() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(&dir.path().join("store.db")).unwrap();
    let subject = other(1, "{}").subject.unwrap();

    let touched = store.ingest(&[other(1, "{}"), other(3, "{}")]).unwrap();
    let again = store.ingest(&[other(1, "{}")]).unwrap();
    let conflicting = store.ingest(&[other(3, "[]"), other(4, "{}")]).unwrap();

    assert_eq!(touched, [subject]);
    assert_eq!(again, []);
    // The conflicting event is left out; the next one still goes in.
    assert_eq!(conflicting, [subject]);
    assert_eq!(store.subject_events(subject).unwrap().len(), 3);
    assert_eq!(
        store.holds().unwrap(),
        [(MachineId::from_uuid(Uuid::from_u128(7)), 4)]
    );
    assert_eq!(store.last_own().unwrap(), 0);
}
