//! Sharing a Task with a Collaborator: the key pair every Machine of an
//! Account derives, and sealing a Task key to its public half.

use std::fmt::{self, Write as _};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hpke::kdf::HkdfSha256;
use hpke::kem::X25519HkdfSha256;
use hpke::rand_core::{CryptoRng, RngCore};
use hpke::{Deserializable as _, Kem, OpModeR, OpModeS, Serializable as _, aead::AesGcm256};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;
use x25519_dalek::StaticSecret;
use zeroize::Zeroizing;

use crate::CryptoError;
use crate::derive::{COLLABORATOR_INFO, expand};
use crate::event::EventKey;
use crate::secret::AccountKey;

type Hpke = X25519HkdfSha256;

/// An X25519 public key: what a Collaborator is invited with. Safe to show.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PublicKey([u8; 32]);

impl PublicKey {
    /// The key with these bytes.
    #[must_use]
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The key's 32 bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// The key as standard, padded base64.
    #[must_use]
    pub fn to_base64(&self) -> String {
        STANDARD.encode(self.0)
    }

    /// Reads a key written by [`to_base64`](Self::to_base64).
    ///
    /// # Errors
    ///
    /// [`CryptoError::Malformed`] when `text` isn't base64 of 32 bytes.
    pub fn from_base64(text: &str) -> Result<Self, CryptoError> {
        let decoded = STANDARD
            .decode(text.trim())
            .map_err(|_| CryptoError::Malformed { what: "PublicKey" })?;
        <[u8; 32]>::try_from(decoded.as_slice())
            .map(Self)
            .map_err(|_| CryptoError::Malformed { what: "PublicKey" })
    }

    /// What two people read out to each other to be sure the key is the one
    /// they meant: the first 16 bytes of its SHA-256, as lowercase hex in
    /// eight groups of four, `0123 4567 89ab cdef 0123 4567 89ab cdef`.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        let digest = Sha256::digest(self.0);
        let mut text = String::with_capacity(39);
        for (index, byte) in digest.iter().take(16).enumerate() {
            if index > 0 && index % 2 == 0 {
                text.push(' ');
            }
            let _ = write!(text, "{byte:02x}");
        }
        text
    }
}

/// The key pair an Account is invited to Tasks with. Every Machine of the
/// Account derives the same one from the Account key, so any of them can open
/// a Task key sealed to [`public`](Self::public).
pub struct CollaboratorKeyPair {
    secret: StaticSecret,
    public: PublicKey,
}

impl CollaboratorKeyPair {
    /// The Account's key pair.
    #[must_use]
    pub fn of(account: &AccountKey) -> Self {
        let bytes = expand::<32>(account.as_bytes(), &[COLLABORATOR_INFO]);
        let secret = StaticSecret::from(*bytes);
        let public = PublicKey(x25519_dalek::PublicKey::from(&secret).to_bytes());
        Self { secret, public }
    }

    /// The half to give away.
    #[must_use]
    pub fn public(&self) -> PublicKey {
        self.public
    }

    /// The pair as HPKE's sender keys.
    fn hpke(&self) -> Result<(<Hpke as Kem>::PrivateKey, <Hpke as Kem>::PublicKey), CryptoError> {
        let malformed = || CryptoError::Malformed {
            what: "CollaboratorKeyPair",
        };
        let secret = Zeroizing::new(self.secret.to_bytes());
        let private =
            <Hpke as Kem>::PrivateKey::from_bytes(secret.as_slice()).map_err(|_| malformed())?;
        let public = <Hpke as Kem>::PublicKey::from_bytes(self.public.as_bytes())
            .map_err(|_| malformed())?;
        Ok((private, public))
    }
}

impl fmt::Debug for CollaboratorKeyPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CollaboratorKeyPair")
            .field("public", &self.public)
            .finish_non_exhaustive()
    }
}

/// A Task key sealed to a Collaborator: HPKE's encapsulated key, then the
/// AES-256-GCM ciphertext. Safe to keep on the Sync server.
#[derive(Clone, PartialEq, Eq)]
pub struct SealedKey(Vec<u8>);

impl SealedKey {
    const ENCAPPED_LEN: usize = 32;
    const LEN: usize = Self::ENCAPPED_LEN + 32 + 16;

    /// The sealed key as standard, padded base64.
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
        let bytes = STANDARD
            .decode(text.trim())
            .map_err(|_| CryptoError::Malformed { what: "SealedKey" })?;
        if bytes.len() == Self::LEN {
            Ok(Self(bytes))
        } else {
            Err(CryptoError::Malformed { what: "SealedKey" })
        }
    }
}

impl fmt::Debug for SealedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SealedKey")
            .field("len", &self.0.len())
            .finish()
    }
}

/// HPKE's random source: the operating system's. `RngCore` can't fail, so a
/// failure is remembered, the buffer is zeroed, and the caller discards
/// whatever came out.
#[derive(Default)]
struct SystemRng {
    failed: bool,
}

impl RngCore for SystemRng {
    fn next_u32(&mut self) -> u32 {
        hpke::rand_core::impls::next_u32_via_fill(self)
    }

    fn next_u64(&mut self) -> u64 {
        hpke::rand_core::impls::next_u64_via_fill(self)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        if getrandom::fill(dest).is_err() {
            self.failed = true;
            dest.fill(0);
        }
    }
}

impl CryptoRng for SystemRng {}

/// HPKE's `info`: ties a sealed key to its Task and epoch.
fn info(task: Uuid, epoch: u32) -> Vec<u8> {
    [
        b"concierge sealed task key v1".as_slice(),
        task.as_bytes(),
        &epoch.to_be_bytes(),
    ]
    .concat()
}

/// Seals a Task key so only `recipient`'s Account can open it, and only
/// believing it came from `sender`'s (HPKE auth mode: X25519-HKDF-SHA256,
/// HKDF-SHA256, AES-256-GCM). Without the sender's key in it, a server could
/// seal a key of its own and pass it off as any Account's invitation.
///
/// # Errors
///
/// [`CryptoError::Malformed`] when `recipient` is not a usable public key;
/// [`CryptoError::Randomness`] when the operating system has no random bytes.
pub fn seal_task_key(
    sender: &CollaboratorKeyPair,
    recipient: &PublicKey,
    task: Uuid,
    epoch: u32,
    key: &EventKey,
) -> Result<SealedKey, CryptoError> {
    let malformed = || CryptoError::Malformed {
        what: "recipient public key",
    };
    let public =
        <Hpke as Kem>::PublicKey::from_bytes(recipient.as_bytes()).map_err(|_| malformed())?;
    let mut rng = SystemRng::default();
    let sealed = hpke::single_shot_seal::<AesGcm256, HkdfSha256, Hpke, _>(
        &OpModeS::Auth(sender.hpke()?),
        &public,
        &info(task, epoch),
        key.as_bytes(),
        &[],
        &mut rng,
    );
    if rng.failed {
        return Err(CryptoError::Randomness);
    }
    let (encapped, ciphertext) = sealed.map_err(|_| malformed())?;
    Ok(SealedKey(
        [encapped.to_bytes().as_slice(), &ciphertext].concat(),
    ))
}

/// Opens a Task key sealed to this Account's key pair by the Account whose
/// public key is `sender`.
///
/// # Errors
///
/// [`CryptoError::Unreadable`] when it was sealed to another key pair, by
/// another sender, for another Task or epoch, or was changed;
/// [`CryptoError::Malformed`] when `sender` isn't a usable public key.
pub fn open_task_key(
    pair: &CollaboratorKeyPair,
    sender: &PublicKey,
    task: Uuid,
    epoch: u32,
    sealed: &SealedKey,
) -> Result<EventKey, CryptoError> {
    let malformed = || CryptoError::Malformed { what: "SealedKey" };
    let (encapped, ciphertext) = sealed
        .0
        .split_at_checked(SealedKey::ENCAPPED_LEN)
        .ok_or_else(malformed)?;
    let encapped = <Hpke as Kem>::EncappedKey::from_bytes(encapped).map_err(|_| malformed())?;
    let secret = Zeroizing::new(pair.secret.to_bytes());
    let private =
        <Hpke as Kem>::PrivateKey::from_bytes(secret.as_slice()).map_err(|_| malformed())?;
    let sender = <Hpke as Kem>::PublicKey::from_bytes(sender.as_bytes()).map_err(|_| {
        CryptoError::Malformed {
            what: "sender public key",
        }
    })?;
    let plain = hpke::single_shot_open::<AesGcm256, HkdfSha256, Hpke>(
        &OpModeR::Auth(sender),
        &private,
        &encapped,
        &info(task, epoch),
        ciphertext,
        &[],
    )
    .map_err(|_| CryptoError::Unreadable)?;
    let plain = Zeroizing::new(plain);
    <[u8; 32]>::try_from(plain.as_slice())
        .map(EventKey::from_bytes)
        .map_err(|_| malformed())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derive::task_key;

    const TASK: Uuid = Uuid::from_u128(0xAA);

    fn pair(byte: u8) -> CollaboratorKeyPair {
        CollaboratorKeyPair::of(&AccountKey::from_bytes([byte; 32]))
    }

    #[test]
    fn every_machine_of_an_account_derives_the_same_pair() {
        assert_eq!(pair(1).public(), pair(1).public());
        assert_ne!(pair(1).public(), pair(2).public());
    }

    #[test]
    fn the_public_key_round_trips_through_base64() {
        let public = pair(1).public();
        assert_eq!(PublicKey::from_base64(&public.to_base64()).unwrap(), public);
        assert!(PublicKey::from_base64("AAAA").is_err());
        assert!(PublicKey::from_base64("***").is_err());
    }

    #[test]
    fn fingerprint_is_eight_groups_of_four_lowercase_hex() {
        let fingerprint = pair(1).public().fingerprint();
        let groups: Vec<&str> = fingerprint.split(' ').collect();
        assert_eq!(groups.len(), 8);
        assert!(groups.iter().all(|group| {
            group.len() == 4
                && group
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        }));
        assert_ne!(fingerprint, pair(2).public().fingerprint());
    }

    #[test]
    fn known_answers() {
        let public = pair(0x42).public();
        assert_eq!(
            public.to_base64(),
            "VDJY07majTmMRgDLuJI6UdAngzbY/j+XUHIE5IoNrFk="
        );
        assert_eq!(
            public.fingerprint(),
            "12e8 bbac cf1a 86eb 9cda f7e1 d1cd 145c"
        );
    }

    #[test]
    fn debug_prints_no_secret() {
        let shown = format!("{:?}", pair(1));
        assert!(shown.starts_with("CollaboratorKeyPair { public: PublicKey("));
        assert!(shown.ends_with(".. }"));
    }

    #[test]
    fn a_collaborator_opens_the_task_key_sealed_to_them() {
        let key = task_key(&AccountKey::from_bytes([9; 32]), TASK, 3);
        let sealed = seal_task_key(&pair(9), &pair(1).public(), TASK, 3, &key).unwrap();
        assert_eq!(
            open_task_key(&pair(1), &pair(9).public(), TASK, 3, &sealed).unwrap(),
            key
        );
    }

    #[test]
    fn sealing_twice_gives_different_bytes() {
        let key = EventKey::from_bytes([4; 32]);
        let first = seal_task_key(&pair(9), &pair(1).public(), TASK, 0, &key).unwrap();
        let second = seal_task_key(&pair(9), &pair(1).public(), TASK, 0, &key).unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn nobody_else_opens_it() {
        let key = EventKey::from_bytes([4; 32]);
        let sealed = seal_task_key(&pair(9), &pair(1).public(), TASK, 0, &key).unwrap();
        assert_eq!(
            open_task_key(&pair(2), &pair(9).public(), TASK, 0, &sealed),
            Err(CryptoError::Unreadable)
        );
    }

    #[test]
    fn a_key_sealed_by_another_sender_is_refused() {
        // What a server would forge: a key of its own, sealed to Bo with a
        // key pair it holds, passed off as Ada's (pair 9).
        let key = EventKey::from_bytes([4; 32]);
        let forged = seal_task_key(&pair(7), &pair(1).public(), TASK, 0, &key).unwrap();
        assert_eq!(
            open_task_key(&pair(1), &pair(9).public(), TASK, 0, &forged),
            Err(CryptoError::Unreadable)
        );
        assert_eq!(
            open_task_key(&pair(1), &pair(7).public(), TASK, 0, &forged).unwrap(),
            key
        );
    }

    #[test]
    fn a_low_order_sender_key_is_refused() {
        let key = EventKey::from_bytes([4; 32]);
        let sealed = seal_task_key(&pair(9), &pair(1).public(), TASK, 0, &key).unwrap();
        assert!(
            open_task_key(&pair(1), &PublicKey::from_bytes([0; 32]), TASK, 0, &sealed).is_err()
        );
    }

    #[test]
    fn another_task_or_epoch_does_not_open_it() {
        let key = EventKey::from_bytes([4; 32]);
        let sealed = seal_task_key(&pair(9), &pair(1).public(), TASK, 0, &key).unwrap();
        assert_eq!(
            open_task_key(
                &pair(1),
                &pair(9).public(),
                Uuid::from_u128(0xBB),
                0,
                &sealed
            ),
            Err(CryptoError::Unreadable)
        );
        assert_eq!(
            open_task_key(&pair(1), &pair(9).public(), TASK, 1, &sealed),
            Err(CryptoError::Unreadable)
        );
    }

    #[test]
    fn a_changed_sealed_key_does_not_open() {
        let key = EventKey::from_bytes([4; 32]);
        let sealed = seal_task_key(&pair(9), &pair(1).public(), TASK, 0, &key).unwrap();
        for index in 0..sealed.0.len() {
            let mut bytes = sealed.0.clone();
            bytes[index] ^= 1;
            assert!(
                open_task_key(&pair(1), &pair(9).public(), TASK, 0, &SealedKey(bytes)).is_err()
            );
        }
    }

    #[test]
    fn a_sealed_key_round_trips_through_base64() {
        let key = EventKey::from_bytes([4; 32]);
        let sealed = seal_task_key(&pair(9), &pair(1).public(), TASK, 0, &key).unwrap();
        assert_eq!(sealed.0.len(), SealedKey::LEN);
        assert_eq!(SealedKey::from_base64(&sealed.to_base64()).unwrap(), sealed);
        assert!(SealedKey::from_base64("AAAA").is_err());
    }

    #[test]
    fn a_low_order_public_key_is_refused() {
        let key = EventKey::from_bytes([4; 32]);
        let result = seal_task_key(&pair(9), &PublicKey::from_bytes([0; 32]), TASK, 0, &key);
        assert!(matches!(result, Err(CryptoError::Malformed { .. })));
    }
}
