//! The 32-byte secret key types, and the randomness they come from.

use base64::Engine;
use zeroize::Zeroize as _;

use crate::CryptoError;

/// Fills an array from the operating system's randomness.
pub(crate) fn random<const N: usize>() -> Result<[u8; N], CryptoError> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|_| CryptoError::Randomness)?;
    Ok(bytes)
}

/// Defines a 32-byte secret key: wiped when dropped, compared in constant
/// time, `Debug` without its bytes, and stored as standard base64.
macro_rules! secret_key {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone)]
        pub struct $name([u8; 32]);

        impl $name {
            /// The key with these bytes.
            #[must_use]
            pub fn from_bytes(bytes: [u8; 32]) -> Self {
                Self(bytes)
            }

            pub(crate) fn as_bytes(&self) -> &[u8; 32] {
                &self.0
            }

            /// The key as standard, padded base64, for storage.
            #[must_use]
            pub fn to_base64(&self) -> String {
                use base64::Engine as _;
                base64::engine::general_purpose::STANDARD.encode(self.0)
            }

            /// Reads a key written by [`to_base64`](Self::to_base64).
            ///
            /// # Errors
            ///
            /// [`CryptoError::Malformed`] when `text` isn't base64 of
            /// exactly 32 bytes.
            pub fn from_base64(text: &str) -> Result<Self, CryptoError> {
                $crate::secret::decode_key(
                    &base64::engine::general_purpose::STANDARD,
                    text,
                    stringify!($name),
                )
                .map(Self)
            }
        }

        impl Drop for $name {
            fn drop(&mut self) {
                zeroize::Zeroize::zeroize(&mut self.0);
            }
        }

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                subtle::ConstantTimeEq::ct_eq(&self.0[..], &other.0[..]).into()
            }
        }

        impl Eq for $name {}

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }
    };
}

pub(crate) use secret_key;

/// Decodes a key of 32 bytes from `text`, its outer whitespace dropped, in
/// `engine`'s alphabet. The decoded buffer is wiped, also when its length
/// is wrong.
///
/// # Errors
///
/// [`CryptoError::Malformed`], naming `what`, when `text` isn't base64 of
/// exactly 32 bytes.
pub(crate) fn decode_key(
    engine: &impl Engine,
    text: &str,
    what: &'static str,
) -> Result<[u8; 32], CryptoError> {
    let malformed = || CryptoError::Malformed { what };
    let mut decoded = engine.decode(text.trim()).map_err(|_| malformed())?;
    let key = <[u8; 32]>::try_from(decoded.as_slice()).map_err(|_| malformed());
    decoded.zeroize();
    key
}

secret_key! {
    /// The root secret of an Account: every other key is derived from it.
    /// Never leaves a Machine except wrapped by a Recovery key.
    AccountKey
}

impl AccountKey {
    /// A fresh random Account key.
    ///
    /// # Errors
    ///
    /// [`CryptoError::Randomness`] when the operating system has none to give.
    pub fn generate() -> Result<Self, CryptoError> {
        random().map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_key_round_trips_through_base64() {
        let key = AccountKey::generate().unwrap();
        assert_eq!(AccountKey::from_base64(&key.to_base64()).unwrap(), key);
    }

    #[test]
    fn generated_keys_differ() {
        assert_ne!(
            AccountKey::generate().unwrap(),
            AccountKey::generate().unwrap()
        );
    }

    #[test]
    fn base64_of_the_wrong_length_or_alphabet_is_malformed() {
        assert!(matches!(
            AccountKey::from_base64("AAAA"),
            Err(CryptoError::Malformed { what: "AccountKey" })
        ));
        assert!(AccountKey::from_base64("not base64 at all!").is_err());
        assert!(AccountKey::from_base64("").is_err());
    }

    #[test]
    fn debug_prints_no_bytes() {
        let key = AccountKey::from_bytes([7; 32]);
        let shown = format!("{key:?}");
        assert_eq!(shown, "AccountKey { .. }");
    }

    #[test]
    fn equality_compares_every_byte() {
        let mut bytes = [3u8; 32];
        let key = AccountKey::from_bytes(bytes);
        bytes[31] ^= 1;
        assert_ne!(key, AccountKey::from_bytes(bytes));
    }
}
