//! Sealing the log's events.

use sha2::{Digest as _, Sha256};
use uuid::Uuid;

use crate::CryptoError;
use crate::aead::{NONCE_LEN, siv_open, siv_seal};
use crate::secret::secret_key;

secret_key! {
    /// A key that seals events: one Task's in one epoch, one Project's, or the
    /// Account's own. Derived from the Account key; a Collaborator gets a
    /// Task's through [`seal_task_key`](crate::seal_task_key).
    EventKey
}

impl EventKey {
    /// Seals one event.
    ///
    /// The nonce is the first 12 bytes of SHA-256 over a fixed label, the
    /// Machine id and the sequence number, so it is never chosen twice under
    /// one key (a Machine numbers its events without gaps or repeats), and a
    /// retried event encrypts to the same bytes. `aad` is authenticated, not
    /// sealed: the server reads it as the envelope.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Malformed`] when `plaintext` is too long for the cipher.
    pub fn seal(
        &self,
        machine: Uuid,
        sequence: u64,
        aad: &[u8],
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        siv_seal(self.as_bytes(), nonce(machine, sequence), aad, plaintext)
    }

    /// Opens an event sealed by [`seal`](Self::seal) with the same Machine,
    /// sequence number and `aad`.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Unreadable`] when any of them differ, the key is
    /// another, or the ciphertext was changed.
    pub fn open(
        &self,
        machine: Uuid,
        sequence: u64,
        aad: &[u8],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        siv_open(self.as_bytes(), nonce(machine, sequence), aad, ciphertext)
    }
}

fn nonce(machine: Uuid, sequence: u64) -> [u8; NONCE_LEN] {
    let digest = Sha256::new()
        .chain_update(b"concierge event nonce v1")
        .chain_update(machine.as_bytes())
        .chain_update(sequence.to_be_bytes())
        .finalize();
    // A SHA-256 digest is 32 bytes, so its first 12 are always there.
    digest
        .as_slice()
        .first_chunk::<NONCE_LEN>()
        .copied()
        .unwrap_or([0; NONCE_LEN])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::hex;

    const MACHINE: Uuid = Uuid::from_u128(1);

    fn key() -> EventKey {
        EventKey::from_bytes([5; 32])
    }

    #[test]
    fn seal_then_open_gives_the_plaintext_back() {
        let sealed = key().seal(MACHINE, 1, b"envelope", b"hello").unwrap();
        assert_eq!(
            key().open(MACHINE, 1, b"envelope", &sealed).unwrap(),
            b"hello"
        );
        let empty = key().seal(MACHINE, 2, b"", b"").unwrap();
        assert_eq!(
            key().open(MACHINE, 2, b"", &empty).unwrap(),
            Vec::<u8>::new()
        );
    }

    #[test]
    fn a_retried_event_encrypts_to_the_same_bytes() {
        let first = key().seal(MACHINE, 9, b"aad", b"payload").unwrap();
        assert_eq!(first, key().seal(MACHINE, 9, b"aad", b"payload").unwrap());
    }

    #[test]
    fn another_machine_or_sequence_gives_other_bytes() {
        let base = key().seal(MACHINE, 1, b"", b"payload").unwrap();
        assert_ne!(
            base,
            key().seal(Uuid::from_u128(2), 1, b"", b"payload").unwrap()
        );
        assert_ne!(base, key().seal(MACHINE, 2, b"", b"payload").unwrap());
    }

    #[test]
    fn opening_with_other_inputs_fails() {
        let sealed = key().seal(MACHINE, 1, b"aad", b"payload").unwrap();
        let unreadable = Err(CryptoError::Unreadable);
        assert_eq!(
            key().open(Uuid::from_u128(2), 1, b"aad", &sealed),
            unreadable
        );
        assert_eq!(key().open(MACHINE, 2, b"aad", &sealed), unreadable);
        assert_eq!(key().open(MACHINE, 1, b"other", &sealed), unreadable);
        assert_eq!(
            EventKey::from_bytes([6; 32]).open(MACHINE, 1, b"aad", &sealed),
            unreadable
        );
    }

    #[test]
    fn a_changed_ciphertext_fails() {
        let sealed = key().seal(MACHINE, 1, b"aad", b"payload").unwrap();
        for index in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[index] ^= 0x80;
            assert_eq!(
                key().open(MACHINE, 1, b"aad", &changed),
                Err(CryptoError::Unreadable)
            );
        }
        assert_eq!(
            key().open(MACHINE, 1, b"aad", &sealed[..sealed.len() - 1]),
            Err(CryptoError::Unreadable)
        );
        assert_eq!(
            key().open(MACHINE, 1, b"aad", &[]),
            Err(CryptoError::Unreadable)
        );
    }

    #[test]
    fn ciphertext_is_the_plaintext_plus_a_tag() {
        let sealed = key().seal(MACHINE, 1, b"", b"12345").unwrap();
        assert_eq!(sealed.len(), 5 + 16);
    }

    #[test]
    fn the_key_round_trips_through_base64() {
        let key = key();
        assert_eq!(EventKey::from_base64(&key.to_base64()).unwrap(), key);
    }

    // The same event sealed by Python's `cryptography` (AESGCMSIV) with the
    // nonce taken from `hashlib`: the format cannot drift.
    #[test]
    fn known_answer() {
        let machine = Uuid::from_u128(0x0011_2233_4455_6677_8899_aabb_ccdd_eeff);
        let sealed = key()
            .seal(machine, 42, b"envelope", b"{\"kind\":\"x\"}")
            .unwrap();
        assert_eq!(
            hex(&sealed),
            "df1805b39afdb4b0ff15b3967d619dd8b0700ac371c2863186cc9418"
        );
    }
}
