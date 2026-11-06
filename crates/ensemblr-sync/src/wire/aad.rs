//! The bytes of an envelope that a payload's encryption authenticates
//! (ADR 0098).
//!
//! A Machine encrypts each payload with the rest of its envelope as the
//! associated data, so a server that changes a fact in the envelope, or
//! moves a payload to another event, makes the payload unreadable rather
//! than wrong. Every Machine has to build the same bytes from the same
//! envelope, so the layout is fixed here, and a change to it is a new
//! label.

use super::WireEvent;

/// What the bytes start with. A later layout gets another label.
pub const ENVELOPE_LABEL: &[u8] = b"concierge event envelope v1";

impl WireEvent {
    /// The envelope's bytes the payload's encryption authenticates: every
    /// field but [`WireEvent::payload`], [`WireEvent::tombstone`] and
    /// [`WireEvent::moved_in`], in this order, with integers big-endian:
    ///
    /// | Field | Bytes |
    /// | --- | --- |
    /// | label | [`ENVELOPE_LABEL`] |
    /// | `machine` | 16 |
    /// | `sequence` | 8, unsigned |
    /// | `hlc` | 8, signed |
    /// | `task` | 1 (0 for none, 1 for one), then 16 if there is one |
    /// | `scope` | as `task` |
    /// | `key` | 4 for its length in bytes, then its UTF-8 |
    /// | `starts_task` | 1 (0 or 1) |
    /// | `invites` | as `task` |
    /// | `removes` | as `task` |
    /// | `sealed` | 4 for how many; for each in the order sent, 16 for the Account, 4 for the epoch, then the sealed key's text as `key` is |
    /// | `blobs` | 4 for how many; then each one's 32 bytes, sorted, each once |
    ///
    /// The blobs are sorted because the server answers with them in the
    /// order of their hashes. A tombstone has no payload to authenticate.
    #[must_use]
    pub fn associated_data(&self) -> Vec<u8> {
        let mut bytes = ENVELOPE_LABEL.to_vec();
        bytes.extend_from_slice(self.machine.uuid().as_bytes());
        bytes.extend_from_slice(&self.sequence.to_be_bytes());
        bytes.extend_from_slice(&self.hlc.to_be_bytes());
        id(&mut bytes, self.task);
        id(&mut bytes, self.scope);
        text(&mut bytes, &self.key);
        bytes.push(u8::from(self.starts_task));
        id(&mut bytes, self.invites.map(ensemblr_base::AccountId::uuid));
        id(&mut bytes, self.removes.map(ensemblr_base::AccountId::uuid));
        count(&mut bytes, self.sealed.len());
        for sealed in &self.sealed {
            bytes.extend_from_slice(sealed.account.uuid().as_bytes());
            bytes.extend_from_slice(&sealed.epoch.to_be_bytes());
            text(&mut bytes, &sealed.key);
        }
        let mut blobs: Vec<[u8; 32]> = self.blobs.iter().map(|blob| *blob.as_bytes()).collect();
        blobs.sort_unstable();
        blobs.dedup();
        count(&mut bytes, blobs.len());
        for blob in blobs {
            bytes.extend_from_slice(&blob);
        }
        bytes
    }
}

/// An optional id: a byte that says whether there is one, then the id.
fn id(bytes: &mut Vec<u8>, id: Option<uuid::Uuid>) {
    match id {
        Some(id) => {
            bytes.push(1);
            bytes.extend_from_slice(id.as_bytes());
        }
        None => bytes.push(0),
    }
}

/// Text, after its length.
fn text(bytes: &mut Vec<u8>, text: &str) {
    count(bytes, text.len());
    bytes.extend_from_slice(text.as_bytes());
}

/// A length or a count, in 4 bytes. Nothing on the wire comes near 4 GiB,
/// and one that did would still make the bytes differ.
fn count(bytes: &mut Vec<u8>, count: usize) {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    bytes.extend_from_slice(&count.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use ensemblr_base::{AccountId, MachineId};
    use ensemblr_event::BlobHash;
    use uuid::Uuid;

    use super::super::{SealedKeyFor, WireEvent};

    fn envelope() -> WireEvent {
        WireEvent {
            machine: MachineId::from_uuid(Uuid::from_u128(1)),
            sequence: 7,
            hlc: 42,
            task: Some(Uuid::from_u128(2)),
            scope: Some(Uuid::from_u128(2)),
            key: "task:0".to_owned(),
            starts_task: false,
            invites: Some(AccountId::from_uuid(Uuid::from_u128(3))),
            removes: None,
            sealed: vec![SealedKeyFor {
                account: AccountId::from_uuid(Uuid::from_u128(3)),
                epoch: 0,
                key: "c2VhbGVk".to_owned(),
            }],
            blobs: vec![BlobHash::of(b"b"), BlobHash::of(b"a")],
            tombstone: false,
            moved_in: false,
            payload: "cGF5bG9hZA==".to_owned(),
        }
    }

    #[test]
    fn every_fact_of_the_envelope_changes_the_bytes() {
        let base = envelope().associated_data();
        let changes: [fn(&mut WireEvent); 11] = [
            |event| event.machine = MachineId::from_uuid(Uuid::from_u128(9)),
            |event| event.sequence = 8,
            |event| event.hlc = 43,
            |event| event.task = None,
            |event| event.scope = Some(Uuid::from_u128(9)),
            |event| event.key = "task:1".to_owned(),
            |event| event.starts_task = true,
            |event| event.invites = None,
            |event| event.removes = event.invites,
            |event| event.sealed[0].epoch = 1,
            |event| event.blobs.truncate(1),
        ];
        for (index, change) in changes.iter().enumerate() {
            let mut event = envelope();
            change(&mut event);
            assert_ne!(event.associated_data(), base, "change {index}");
        }
    }

    #[test]
    fn the_payload_the_tombstone_and_moved_in_marks_and_the_order_of_blobs_dont() {
        let base = envelope().associated_data();
        let mut changed = envelope();
        changed.payload = String::new();
        changed.tombstone = true;
        // A Machine from before the mark reads the event it marks.
        changed.moved_in = true;
        changed.blobs.reverse();
        changed.blobs.push(changed.blobs[0]);
        assert_eq!(changed.associated_data(), base);
    }

    #[test]
    fn the_layout_is_fixed() {
        let bytes = envelope().associated_data();
        assert!(bytes.starts_with(b"concierge event envelope v1"));
        // Label, Machine, sequence, clock, Task, scope, key, start, invites,
        // removes, one sealed key and two blobs.
        let expected =
            27 + 16 + 8 + 8 + 17 + 17 + (4 + 6) + 1 + 17 + 1 + 4 + (16 + 4 + 4 + 8) + 4 + 2 * 32;
        assert_eq!(bytes.len(), expected);
    }
}
