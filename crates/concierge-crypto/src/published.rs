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

impl PublishedKey {
    /// Seals a copy as `nonce ‖ ciphertext ‖ tag`: a random 12-byte nonce,
    /// then AES-256-GCM with no associated data. That is the layout
    /// `WebCrypto`'s `AES-GCM` takes with `iv` = the first 12 bytes.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Randomness`] when the operating system has no random
    /// bytes; [`CryptoError::Malformed`] when `plaintext` is too long.
    pub fn seal(&self, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.seal_with_nonce(random()?, plaintext)
    }

    fn seal_with_nonce(
        &self,
        nonce: [u8; NONCE_LEN],
        plaintext: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let sealed = gcm_seal(self.as_bytes(), nonce, plaintext)?;
        Ok([nonce.as_slice(), &sealed].concat())
    }

    /// Opens what [`seal`](Self::seal) wrote.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Malformed`] when `sealed` is too short to hold a nonce
    /// and a tag; [`CryptoError::Unreadable`] when the key is another or the
    /// bytes changed.
    pub fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let (nonce, ciphertext) = split_nonce(sealed, "Published copy")?;
        gcm_open(self.as_bytes(), nonce, ciphertext)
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

    fn key() -> PublishedKey {
        PublishedKey::from_bytes([0x33; 32])
    }

    #[test]
    fn seal_then_open_gives_the_plaintext_back() {
        let sealed = key().seal(b"# A page").unwrap();
        assert_eq!(key().open(&sealed).unwrap(), b"# A page");
    }

    #[test]
    fn layout_is_nonce_then_ciphertext_then_tag() {
        let sealed = key().seal(b"12345").unwrap();
        assert_eq!(sealed.len(), 12 + 5 + 16);
    }

    #[test]
    fn every_seal_uses_a_new_nonce() {
        assert_ne!(key().seal(b"same").unwrap(), key().seal(b"same").unwrap());
    }

    #[test]
    fn another_key_a_changed_byte_or_a_short_input_fails() {
        let sealed = key().seal(b"# A page").unwrap();
        assert_eq!(
            PublishedKey::from_bytes([0x34; 32]).open(&sealed),
            Err(CryptoError::Unreadable)
        );
        for index in 0..sealed.len() {
            let mut changed = sealed.clone();
            changed[index] ^= 1;
            assert_eq!(key().open(&changed), Err(CryptoError::Unreadable));
        }
        assert!(matches!(
            key().open(&sealed[..27]),
            Err(CryptoError::Malformed { .. })
        ));
        assert!(matches!(
            key().open(&[]),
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

    // The vector the Sync server's JavaScript is tested against: key
    // `[0x33; 32]`, nonce `00 01 … 0b`, sealed by Python's `cryptography`
    // AESGCM. `WebCrypto` opens it with `{ name: "AES-GCM", iv: nonce }`.
    const VECTOR_NONCE: [u8; NONCE_LEN] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
    const VECTOR_PLAINTEXT: &[u8] = b"# Hello from a Published copy\n";
    const VECTOR_CIPHERTEXT: &str = "3b87465f870c61db7d7c9109640a92cca229a62df647ba47126e923881a4276cd658911b2b9043e66c3d27b7b470";

    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len() / 2)
            .map(|index| u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn known_answer_opens_and_reseals_identically() {
        let sealed = unhex(&format!("{}{}", hex(&VECTOR_NONCE), VECTOR_CIPHERTEXT));
        assert_eq!(key().open(&sealed).unwrap(), VECTOR_PLAINTEXT);
        assert_eq!(
            key()
                .seal_with_nonce(VECTOR_NONCE, VECTOR_PLAINTEXT)
                .unwrap(),
            sealed
        );
    }
}
