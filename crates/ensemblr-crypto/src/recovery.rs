//! The Recovery key: 160 random bits a person writes down, and the wrapping
//! of the Account key under it.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use subtle::ConstantTimeEq as _;
use zeroize::{Zeroize as _, Zeroizing};

use crate::CryptoError;
use crate::aead::{NONCE_LEN, TAG_LEN, Siv, open, seal, split_nonce};
use crate::secret::{AccountKey, random};

const KEK_INFO: &[u8] = b"concierge recovery key v1";
const WRAP_AAD: &[u8] = b"concierge account key v1";
/// Crockford's base32: no I, L, O or U.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const BYTES: usize = 20;
const CHARS: usize = 32;

/// 160 random bits that unlock an Account key on a new Machine. Shown as
/// eight groups of four Crockford base32 characters.
#[derive(Clone)]
pub struct RecoveryKey([u8; BYTES]);

impl RecoveryKey {
    /// A fresh random Recovery key.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Randomness`] when the operating system has none to give.
    pub fn generate() -> Result<Self, CryptoError> {
        random().map(Self)
    }

    /// Reads what a person typed or pasted. Case, spaces and dashes don't
    /// matter, and Crockford's look-alikes count: `I` and `L` are `1`, `O`
    /// is `0`.
    ///
    /// # Errors
    ///
    /// [`CryptoError::BadRecoveryKey`] on a character outside the alphabet
    /// or a length other than 32 characters.
    pub fn parse(text: &str) -> Result<Self, CryptoError> {
        let mut bits = Zeroizing::new(Vec::with_capacity(CHARS));
        for character in text.chars().filter(|c| !c.is_whitespace() && *c != '-') {
            let value = match character.to_ascii_uppercase() {
                'O' => 0,
                'I' | 'L' => 1,
                upper => ALPHABET
                    .iter()
                    .position(|&a| char::from(a) == upper)
                    .and_then(|index| u8::try_from(index).ok())
                    .ok_or_else(|| CryptoError::BadRecoveryKey {
                        reason: format!("{character:?} is not part of a Recovery key"),
                    })?,
            };
            bits.push(value);
        }
        if bits.len() != CHARS {
            return Err(CryptoError::BadRecoveryKey {
                reason: format!(
                    "it has {} characters, and a Recovery key has {CHARS}",
                    bits.len()
                ),
            });
        }
        let mut bytes = [0u8; BYTES];
        for (index, value) in bits.iter().enumerate() {
            for bit in 0..5 {
                let position = index * 5 + bit;
                let set = (value >> (4 - bit)) & 1;
                if let Some(byte) = bytes.get_mut(position / 8) {
                    *byte |= set << (7 - position % 8);
                }
            }
        }
        Ok(Self(bytes))
    }

    /// The key-encryption key: HKDF-SHA256 over the Recovery key's bytes.
    fn kek(&self) -> Zeroizing<[u8; 32]> {
        crate::derive::expand(&self.0, &[KEK_INFO])
    }
}

impl fmt::Display for RecoveryKey {
    /// The key itself, `XXXX-XXXX-…`. Show it only to the person who has to
    /// write it down.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut accumulator = 0u32;
        let mut held = 0;
        let mut written = 0;
        for byte in self.0 {
            accumulator = (accumulator << 8) | u32::from(byte);
            held += 8;
            while held >= 5 {
                held -= 5;
                let index = usize::try_from((accumulator >> held) & 0b1_1111).unwrap_or(0);
                if written > 0 && written % 4 == 0 {
                    f.write_str("-")?;
                }
                if let Some(&letter) = ALPHABET.get(index) {
                    write!(f, "{}", char::from(letter))?;
                }
                written += 1;
            }
            accumulator &= (1 << held) - 1;
        }
        Ok(())
    }
}

impl fmt::Debug for RecoveryKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecoveryKey").finish_non_exhaustive()
    }
}

impl PartialEq for RecoveryKey {
    fn eq(&self, other: &Self) -> bool {
        self.0[..].ct_eq(&other.0[..]).into()
    }
}

impl Eq for RecoveryKey {}

impl Drop for RecoveryKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

/// An Account key sealed under a Recovery key: a random nonce, then the
/// AES-256-GCM-SIV ciphertext. Safe to keep on the Sync server.
#[derive(Clone, PartialEq, Eq)]
pub struct WrappedKey(Vec<u8>);

impl WrappedKey {
    const LEN: usize = NONCE_LEN + 32 + TAG_LEN;

    /// The wrapped key as standard, padded base64.
    #[must_use]
    pub fn to_base64(&self) -> String {
        STANDARD.encode(&self.0)
    }

    /// Reads what [`to_base64`](Self::to_base64) wrote.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Malformed`] when `text` isn't base64 of the right length.
    pub fn from_base64(text: &str) -> Result<Self, CryptoError> {
        decode_exact(text, Self::LEN, "WrappedKey").map(Self)
    }
}

impl fmt::Debug for WrappedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WrappedKey")
            .field("len", &self.0.len())
            .finish()
    }
}

/// Decodes `text`, standard base64 with any outer whitespace, into exactly
/// `len` bytes.
///
/// # Errors
///
/// [`CryptoError::Malformed`], naming `what`, when it isn't.
pub(crate) fn decode_exact(
    text: &str,
    len: usize,
    what: &'static str,
) -> Result<Vec<u8>, CryptoError> {
    STANDARD
        .decode(text.trim())
        .ok()
        .filter(|bytes| bytes.len() == len)
        .ok_or(CryptoError::Malformed { what })
}

/// Seals `account` under `recovery`.
///
/// # Errors
///
/// [`CryptoError::Randomness`] when the operating system has no random bytes.
pub fn wrap(account: &AccountKey, recovery: &RecoveryKey) -> Result<WrappedKey, CryptoError> {
    let nonce = random::<NONCE_LEN>()?;
    let sealed = seal::<Siv>(&recovery.kek(), nonce, WRAP_AAD, account.as_bytes())?;
    Ok(WrappedKey([nonce.as_slice(), &sealed].concat()))
}

/// Opens a wrapped Account key.
///
/// # Errors
///
/// [`CryptoError::WrongRecoveryKey`] when `recovery` isn't the key it was
/// wrapped under, or the bytes were changed.
pub fn unwrap(wrapped: &WrappedKey, recovery: &RecoveryKey) -> Result<AccountKey, CryptoError> {
    let (nonce, ciphertext) = split_nonce(&wrapped.0, "WrappedKey")?;
    let mut plain = open::<Siv>(&recovery.kek(), nonce, WRAP_AAD, ciphertext)
        .map_err(|_| CryptoError::WrongRecoveryKey)?;
    let key = <[u8; 32]>::try_from(plain.as_slice())
        .map(AccountKey::from_bytes)
        .map_err(|_| CryptoError::Malformed { what: "WrappedKey" });
    plain.zeroize();
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recovery(byte: u8) -> RecoveryKey {
        RecoveryKey([byte; BYTES])
    }

    #[test]
    fn displays_as_eight_groups_of_four() {
        let shown = recovery(0xFF).to_string();
        assert_eq!(shown, "ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ");
        let zeros = recovery(0).to_string();
        assert_eq!(zeros, "0000-0000-0000-0000-0000-0000-0000-0000");
        let random = RecoveryKey::generate().unwrap().to_string();
        assert_eq!(random.len(), 39);
        assert_eq!(random.split('-').count(), 8);
        assert!(random.split('-').all(|group| group.len() == 4));
    }

    #[test]
    fn display_matches_a_known_key() {
        // 00 01 02 … 13 as bytes, hand-encoded in Crockford base32.
        let key = RecoveryKey(core::array::from_fn(|i| u8::try_from(i).unwrap()));
        assert_eq!(key.to_string(), "000G-40R4-0M30-E209-185G-R38E-1W81-24GK");
    }

    #[test]
    fn parse_inverts_display() {
        let key = RecoveryKey::generate().unwrap();
        assert_eq!(RecoveryKey::parse(&key.to_string()).unwrap(), key);
    }

    #[test]
    fn parse_forgives_case_spacing_dashes_and_lookalikes() {
        let key = recovery(0x5A);
        let canonical = key.to_string();
        let sloppy = canonical.to_lowercase().replace('-', " ");
        assert_eq!(RecoveryKey::parse(&sloppy).unwrap(), key);
        assert_eq!(
            RecoveryKey::parse(&canonical.replace('-', "")).unwrap(),
            key
        );
        assert_eq!(
            RecoveryKey::parse(&format!("  {canonical}\n")).unwrap(),
            key
        );
        let zeros = RecoveryKey::parse("OOOO-oooo-0000-0000-0000-0000-0000-0000").unwrap();
        assert_eq!(zeros, recovery(0));
        let ones = RecoveryKey::parse("1111-IIII-llll-LLLL-1111-1111-1111-1111").unwrap();
        assert_eq!(ones.to_string(), "1111-1111-1111-1111-1111-1111-1111-1111");
    }

    #[test]
    fn parse_rejects_the_wrong_length_and_characters() {
        let short = RecoveryKey::parse("0000-0000");
        assert!(matches!(short, Err(CryptoError::BadRecoveryKey { .. })));
        let long = RecoveryKey::parse(&"0".repeat(33));
        assert!(matches!(long, Err(CryptoError::BadRecoveryKey { .. })));
        let bad = RecoveryKey::parse("UUUU-0000-0000-0000-0000-0000-0000-0000");
        assert!(matches!(bad, Err(CryptoError::BadRecoveryKey { .. })));
        assert!(RecoveryKey::parse("").is_err());
        assert!(RecoveryKey::parse("ÄÄÄÄ-0000-0000-0000-0000-0000-0000-0000").is_err());
    }

    #[test]
    fn debug_prints_no_bytes() {
        assert_eq!(format!("{:?}", recovery(9)), "RecoveryKey { .. }");
    }

    #[test]
    fn wrap_then_unwrap_gives_the_account_key_back() {
        let account = AccountKey::generate().unwrap();
        let recovery = RecoveryKey::generate().unwrap();
        let wrapped = wrap(&account, &recovery).unwrap();
        assert_eq!(unwrap(&wrapped, &recovery).unwrap(), account);
    }

    #[test]
    fn wrapping_twice_uses_a_new_nonce() {
        let account = AccountKey::from_bytes([1; 32]);
        let recovery = recovery(2);
        assert_ne!(
            wrap(&account, &recovery).unwrap(),
            wrap(&account, &recovery).unwrap()
        );
    }

    #[test]
    fn another_recovery_key_does_not_unwrap() {
        let account = AccountKey::from_bytes([1; 32]);
        let wrapped = wrap(&account, &recovery(2)).unwrap();
        assert_eq!(
            unwrap(&wrapped, &recovery(3)),
            Err(CryptoError::WrongRecoveryKey)
        );
    }

    #[test]
    fn a_changed_wrapped_key_does_not_unwrap() {
        let account = AccountKey::from_bytes([1; 32]);
        let recovery = recovery(2);
        let wrapped = wrap(&account, &recovery).unwrap();
        for index in [0, NONCE_LEN, WrappedKey::LEN - 1] {
            let mut bytes = wrapped.0.clone();
            bytes[index] ^= 1;
            assert_eq!(
                unwrap(&WrappedKey(bytes), &recovery),
                Err(CryptoError::WrongRecoveryKey)
            );
        }
    }

    #[test]
    fn wrapped_key_round_trips_through_base64() {
        let wrapped = wrap(&AccountKey::from_bytes([1; 32]), &recovery(2)).unwrap();
        assert_eq!(
            WrappedKey::from_base64(&wrapped.to_base64()).unwrap(),
            wrapped
        );
        assert!(WrappedKey::from_base64("AAAA").is_err());
        assert!(WrappedKey::from_base64("***").is_err());
    }

    #[test]
    fn a_wrapped_key_from_another_build_still_opens() {
        // Pins the KEK, nonce placement and associated data: wrapped by hand
        // with Python's `cryptography` and a fixed nonce.
        let wrapped = WrappedKey::from_base64(KNOWN_WRAPPED).unwrap();
        let account = unwrap(&wrapped, &recovery(0x11)).unwrap();
        assert_eq!(account, AccountKey::from_bytes([0x22; 32]));
    }

    const KNOWN_WRAPPED: &str =
        "oKGio6SlpqeoqaqrGNpzoXtX1v/Mh35f6fkLygMdSm1vaQ3J8YEJRi8g3pDQqx2DNa0OGAJc3q7kkw/9";
}
