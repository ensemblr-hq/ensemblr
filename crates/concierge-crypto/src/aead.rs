//! The two AEADs, as byte-array functions. Every other module seals through
//! these, so no AEAD type leaks into the public API.

use aes_gcm::Aes256Gcm;
use aes_gcm_siv::Aes256GcmSiv;
use aes_gcm_siv::aead::generic_array::GenericArray;
use aes_gcm_siv::aead::{Aead, KeyInit, Payload};

use crate::CryptoError;

/// The length of both AEADs' nonces.
pub(crate) const NONCE_LEN: usize = 12;
/// The length of both AEADs' authentication tags.
pub(crate) const TAG_LEN: usize = 16;

/// AES-256-GCM-SIV: the nonce is an input, and reusing one under a key leaks
/// only that two plaintexts were equal.
pub(crate) fn siv_seal(
    key: &[u8; 32],
    nonce: [u8; NONCE_LEN],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    Aes256GcmSiv::new(&GenericArray::from(*key))
        .encrypt(
            &GenericArray::from(nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Malformed {
            what: "plaintext (too long to seal)",
        })
}

pub(crate) fn siv_open(
    key: &[u8; 32],
    nonce: [u8; NONCE_LEN],
    aad: &[u8],
    ciphertext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    Aes256GcmSiv::new(&GenericArray::from(*key))
        .decrypt(
            &GenericArray::from(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Unreadable)
}

/// AES-256-GCM, for the Published copies a browser's `WebCrypto` opens. `aad`
/// is its `additionalData`.
pub(crate) fn gcm_seal(
    key: &[u8; 32],
    nonce: [u8; NONCE_LEN],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    Aes256Gcm::new(&GenericArray::from(*key))
        .encrypt(
            &GenericArray::from(nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Malformed {
            what: "plaintext (too long to seal)",
        })
}

pub(crate) fn gcm_open(
    key: &[u8; 32],
    nonce: [u8; NONCE_LEN],
    aad: &[u8],
    ciphertext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    Aes256Gcm::new(&GenericArray::from(*key))
        .decrypt(
            &GenericArray::from(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| CryptoError::Unreadable)
}

/// Splits `nonce ‖ ciphertext`.
pub(crate) fn split_nonce<'a>(
    sealed: &'a [u8],
    what: &'static str,
) -> Result<([u8; NONCE_LEN], &'a [u8]), CryptoError> {
    if sealed.len() < NONCE_LEN + TAG_LEN {
        return Err(CryptoError::Malformed { what });
    }
    let (nonce, ciphertext) = sealed.split_at(NONCE_LEN);
    let nonce = <[u8; NONCE_LEN]>::try_from(nonce).map_err(|_| CryptoError::Malformed { what })?;
    Ok((nonce, ciphertext))
}
