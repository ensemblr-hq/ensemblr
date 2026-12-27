//! Sealing blobs: attachments, files and the like, stored by content.

use crate::CryptoError;
use crate::aead::{NONCE_LEN, Siv, open, seal};
use crate::secret::secret_key;

secret_key! {
    /// The key one blob is sealed under, derived from the Account key and the
    /// blob's content hash by [`blob_key`](crate::blob_key).
    BlobKey
}

/// All zero. Safe because a [`BlobKey`] belongs to one content: it only ever
/// seals that plaintext, so the nonce repeats only for identical plaintext,
/// which AES-256-GCM-SIV leaks no more than the key's equality already does.
/// A fixed nonce is what makes the output deterministic, so the same file is
/// the same blob on the server.
const NONCE: [u8; NONCE_LEN] = [0; NONCE_LEN];

impl BlobKey {
    /// How many bytes sealing adds to a blob: the authentication tag.
    pub const OVERHEAD: u64 = 16;

    /// The key's 32 bytes, which the event that names the blob carries
    /// (ADR 0098).
    #[must_use]
    pub fn to_bytes(&self) -> [u8; 32] {
        *self.as_bytes()
    }

    /// Seals a blob. The same key and plaintext always give the same bytes.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Malformed`] when `plaintext` is too long for the cipher.
    pub fn seal(&self, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        seal::<Siv>(self.as_bytes(), NONCE, &[], plaintext)
    }

    /// Opens a sealed blob.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Unreadable`] when the key is another or the bytes changed.
    pub fn open(&self, ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        open::<Siv>(self.as_bytes(), NONCE, &[], ciphertext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::hex;

    fn key() -> BlobKey {
        BlobKey::from_bytes([8; 32])
    }

    #[test]
    fn seal_then_open_gives_the_plaintext_back() {
        let sealed = key().seal(b"a picture").unwrap();
        assert_eq!(key().open(&sealed).unwrap(), b"a picture");
        let empty = key().seal(b"").unwrap();
        assert_eq!(key().open(&empty).unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn sealing_adds_the_overhead_and_nothing_else() {
        for plaintext in [&b""[..], b"a", b"a picture"] {
            let sealed = key().seal(plaintext).unwrap();
            assert_eq!(
                sealed.len() as u64,
                plaintext.len() as u64 + BlobKey::OVERHEAD
            );
        }
    }

    #[test]
    fn sealing_is_deterministic() {
        assert_eq!(key().seal(b"same").unwrap(), key().seal(b"same").unwrap());
        assert_ne!(key().seal(b"same").unwrap(), key().seal(b"other").unwrap());
        assert_ne!(
            key().seal(b"same").unwrap(),
            BlobKey::from_bytes([9; 32]).seal(b"same").unwrap()
        );
    }

    #[test]
    fn another_key_or_a_changed_byte_fails() {
        let sealed = key().seal(b"a picture").unwrap();
        assert_eq!(
            BlobKey::from_bytes([9; 32]).open(&sealed),
            Err(CryptoError::Unreadable)
        );
        for index in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[index] ^= 1;
            assert_eq!(key().open(&changed), Err(CryptoError::Unreadable));
        }
        assert_eq!(key().open(&[]), Err(CryptoError::Unreadable));
    }

    #[test]
    fn known_answer() {
        let sealed = key().seal(b"concierge blob").unwrap();
        assert_eq!(
            hex(&sealed),
            "02c6233f0539932464d1b8d8e3ff3ff8d0a7bbd5a8498e2fa555f6d73ff2"
        );
    }
}
