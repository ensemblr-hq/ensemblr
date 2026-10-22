//! Sealing Published copies, which a browser opens with `WebCrypto`.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use zeroize::Zeroize as _;

use crate::CryptoError;
use crate::aead::{NONCE_LEN, gcm_open, gcm_seal, split_nonce};
use crate::secret::{random, secret_key};

secret_key! {
    /// The key a Published copy is sealed under, derived by
    /// [`published_key`](crate::published_key). It lives in the link's
    /// fragment, which a browser never sends to the server.
    PublishedKey
}

/// What the associated data of every part of a copy starts with. A later
/// layout gets another label.
const AAD_LABEL: &[u8] = b"concierge published v1";

/// Which part of a copy a ciphertext is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Document,
    File(u32),
}

impl Part {
    /// `label ‖ copy id ‖ "document"`, or `label ‖ copy id ‖ "file" ‖ number`
    /// with the number as 4 bytes big-endian. The id is the 43 characters of
    /// the copy's address, as text, so the browser has them from its path. A
    /// part sealed for one copy, or as one file, opens as nothing else: the
    /// server can't swap files, or move one copy's parts into another.
    fn aad(self, copy_id: &str) -> Vec<u8> {
        let mut aad = [AAD_LABEL, copy_id.as_bytes()].concat();
        match self {
            Self::Document => aad.extend_from_slice(b"document"),
            Self::File(number) => {
                aad.extend_from_slice(b"file");
                aad.extend_from_slice(&number.to_be_bytes());
            }
        }
        aad
    }
}

impl PublishedKey {
    /// Seals the page of the copy `copy_id` as `nonce ‖ ciphertext ‖ tag`: a
    /// random 12-byte nonce, then AES-256-GCM with the part and copy as its
    /// associated data. That is the layout `WebCrypto`'s `AES-GCM` takes with
    /// `iv` = the first 12 bytes.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Randomness`] when the operating system has no random
    /// bytes; [`CryptoError::Malformed`] when `plaintext` is too long.
    pub fn seal_document(&self, copy_id: &str, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.seal_part(Part::Document, copy_id, plaintext)
    }

    /// Seals file `number` of the copy `copy_id`, as
    /// [`seal_document`](Self::seal_document) does.
    ///
    /// # Errors
    ///
    /// As [`seal_document`](Self::seal_document).
    pub fn seal_file(
        &self,
        copy_id: &str,
        number: u32,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.seal_part(Part::File(number), copy_id, plaintext)
    }

    fn seal_part(
        &self,
        part: Part,
        copy_id: &str,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.seal_with_nonce(random()?, &part.aad(copy_id), plaintext)
    }

    fn seal_with_nonce(
        &self,
        nonce: [u8; NONCE_LEN],
        aad: &[u8],
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let sealed = gcm_seal(self.as_bytes(), nonce, aad, plaintext)?;
        Ok([nonce.as_slice(), &sealed].concat())
    }

    /// Opens the page of the copy `copy_id`, as sealed by
    /// [`seal_document`](Self::seal_document).
    ///
    /// # Errors
    ///
    /// [`CryptoError::Malformed`] when `sealed` is too short to hold a nonce
    /// and a tag; [`CryptoError::Unreadable`] when the key or the copy is
    /// another, it is a file, or the bytes changed.
    pub fn open_document(&self, copy_id: &str, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.open_part(Part::Document, copy_id, sealed)
    }

    /// Opens file `number` of the copy `copy_id`, as sealed by
    /// [`seal_file`](Self::seal_file).
    ///
    /// # Errors
    ///
    /// As [`open_document`](Self::open_document); a file of another number
    /// is `Unreadable`.
    pub fn open_file(
        &self,
        copy_id: &str,
        number: u32,
        sealed: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.open_part(Part::File(number), copy_id, sealed)
    }

    fn open_part(&self, part: Part, copy_id: &str, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let (nonce, ciphertext) = split_nonce(sealed, "Published copy")?;
        gcm_open(self.as_bytes(), nonce, &part.aad(copy_id), ciphertext)
    }

    /// The key for a link's fragment: URL-safe base64 with no padding, 43
    /// characters.
    #[must_use]
    pub fn to_base64url(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.as_bytes())
    }

    /// Reads a key from a link's fragment.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Malformed`] when `text` isn't URL-safe base64 of 32 bytes.
    pub fn from_base64url(text: &str) -> Result<Self, CryptoError> {
        let mut decoded =
            URL_SAFE_NO_PAD
                .decode(text.trim())
                .map_err(|_| CryptoError::Malformed {
                    what: "PublishedKey",
                })?;
        let key = <[u8; 32]>::try_from(decoded.as_slice())
            .map(Self::from_bytes)
            .map_err(|_| CryptoError::Malformed {
                what: "PublishedKey",
            });
        decoded.zeroize();
        key
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::hex;

    const ID: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";

    fn key() -> PublishedKey {
        PublishedKey::from_bytes([0x33; 32])
    }

    #[test]
    fn document_and_files_round_trip() {
        let document = key().seal_document(ID, b"# A page").unwrap();
        assert_eq!(key().open_document(ID, &document).unwrap(), b"# A page");
        let file = key().seal_file(ID, 4, b"bytes").unwrap();
        assert_eq!(key().open_file(ID, 4, &file).unwrap(), b"bytes");
    }

    #[test]
    fn layout_is_nonce_then_ciphertext_then_tag() {
        let sealed = key().seal_document(ID, b"12345").unwrap();
        assert_eq!(sealed.len(), 12 + 5 + 16);
    }

    #[test]
    fn every_seal_uses_a_new_nonce() {
        let first = key().seal_document(ID, b"same").unwrap();
        assert_ne!(first, key().seal_document(ID, b"same").unwrap());
    }

    #[test]
    fn a_part_opens_only_as_what_it_was_sealed_as() {
        let file = key().seal_file(ID, 1, b"bytes").unwrap();
        let unreadable = Err(CryptoError::Unreadable);
        // Another file of the same copy, the page, another copy: all swaps
        // the server could make.
        assert_eq!(key().open_file(ID, 2, &file), unreadable);
        assert_eq!(key().open_document(ID, &file), unreadable);
        let other = "BAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
        assert_eq!(key().open_file(other, 1, &file), unreadable);
        let document = key().seal_document(ID, b"page").unwrap();
        assert_eq!(key().open_file(ID, 0, &document), unreadable);
        assert_eq!(key().open_document(other, &document), unreadable);
    }

    #[test]
    fn another_key_a_changed_byte_or_a_short_input_fails() {
        let sealed = key().seal_document(ID, b"# A page").unwrap();
        assert_eq!(
            PublishedKey::from_bytes([0x34; 32]).open_document(ID, &sealed),
            Err(CryptoError::Unreadable)
        );
        for index in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[index] ^= 1;
            assert_eq!(
                key().open_document(ID, &changed),
                Err(CryptoError::Unreadable)
            );
        }
        assert!(matches!(
            key().open_document(ID, &sealed[..27]),
            Err(CryptoError::Malformed { .. })
        ));
        assert!(matches!(
            key().open_document(ID, &[]),
            Err(CryptoError::Malformed { .. })
        ));
    }

    #[test]
    fn the_fragment_key_is_url_safe_and_43_characters() {
        let text = PublishedKey::from_bytes([0xFB; 32]).to_base64url();
        assert_eq!(text.len(), 43);
        assert!(
            text.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
        assert_eq!(
            PublishedKey::from_base64url(&text).unwrap(),
            PublishedKey::from_bytes([0xFB; 32])
        );
        assert!(PublishedKey::from_base64url("AAAA").is_err());
        assert!(PublishedKey::from_base64url("+/+/").is_err());
    }

    // The vectors the Sync server's JavaScript is tested against: key
    // `[0x33; 32]`, the copy id above, sealed by Python's `cryptography`
    // AESGCM with the associated data `concierge published v1` ‖ id ‖
    // `document`, or ‖ `file` ‖ 3 as four bytes. `WebCrypto` opens them with
    // `{ name: "AES-GCM", iv: nonce, additionalData }`.
    const DOCUMENT_NONCE: [u8; NONCE_LEN] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
    const DOCUMENT_PLAINTEXT: &[u8] = b"# Hello from a Published copy\n";
    const DOCUMENT_CIPHERTEXT: &str = "3b87465f870c61db7d7c9109640a92cca229a62df647ba47126e923881a45661070417844a9f6a42794cbb293362";
    const FILE_NONCE: [u8; NONCE_LEN] = [12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23];
    const FILE_CIPHERTEXT: &str = "f85a55431182ad84c77bb3c645a6aaa8fc85e04e0dd72ff17140";

    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len() / 2)
            .map(|index| u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn known_answer_for_the_page_opens_and_reseals_identically() {
        let sealed = unhex(&format!("{}{}", hex(&DOCUMENT_NONCE), DOCUMENT_CIPHERTEXT));
        assert_eq!(
            key().open_document(ID, &sealed).unwrap(),
            DOCUMENT_PLAINTEXT
        );
        let aad = Part::Document.aad(ID);
        assert_eq!(
            key()
                .seal_with_nonce(DOCUMENT_NONCE, &aad, DOCUMENT_PLAINTEXT)
                .unwrap(),
            sealed
        );
    }

    #[test]
    fn known_answer_for_a_file_opens_and_reseals_identically() {
        let sealed = unhex(&format!("{}{}", hex(&FILE_NONCE), FILE_CIPHERTEXT));
        assert_eq!(key().open_file(ID, 3, &sealed).unwrap(), b"file bytes");
        let aad = Part::File(3).aad(ID);
        assert_eq!(
            key()
                .seal_with_nonce(FILE_NONCE, &aad, b"file bytes")
                .unwrap(),
            sealed
        );
    }
}
