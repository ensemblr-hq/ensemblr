//! Blobs: file contents the Sync server keeps under their SHA-256, so a
//! Machine fetches each one by what it holds (ADR 0065).

use std::error::Error;
use std::fmt;
use std::str::FromStr;

use sha2::{Digest, Sha256};

/// How many bytes a [`BlobHash`] holds.
const HASH_LENGTH: usize = 32;

/// The SHA-256 of a blob, which names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlobHash([u8; HASH_LENGTH]);

impl BlobHash {
    /// The hash of `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        let mut hasher = BlobHasher::new();
        hasher.update(bytes);
        hasher.finish()
    }

    /// The hash that has these `bytes`.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; HASH_LENGTH]) -> Self {
        Self(bytes)
    }

    /// The hash's 32 bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; HASH_LENGTH] {
        &self.0
    }
}

/// Shows the hash as 64 lowercase hex characters.
impl fmt::Display for BlobHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl FromStr for BlobHash {
    type Err = InvalidBlobHash;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits = text.as_bytes();
        if digits.len() != HASH_LENGTH * 2 {
            return Err(InvalidBlobHash);
        }
        let mut bytes = [0; HASH_LENGTH];
        let (pairs, _) = digits.as_chunks::<2>();
        for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
            *byte = (nibble(*high).ok_or(InvalidBlobHash)? << 4)
                | nibble(*low).ok_or(InvalidBlobHash)?;
        }
        Ok(Self(bytes))
    }
}

/// The value of a lowercase hex digit.
const fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

/// Text that isn't 64 lowercase hex characters, so it isn't a [`BlobHash`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidBlobHash;

impl fmt::Display for InvalidBlobHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a blob hash is 64 lowercase hex characters")
    }
}

impl Error for InvalidBlobHash {}

/// Hashes a blob that arrives in pieces, such as a file read from disk.
#[derive(Debug, Clone, Default)]
pub struct BlobHasher(Sha256);

impl BlobHasher {
    /// A hasher that has seen nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the next piece.
    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    /// The hash of every piece added, in order.
    #[must_use]
    pub fn finish(self) -> BlobHash {
        BlobHash(self.0.finalize().into())
    }
}

/// A file's bytes on the Sync server: the hash and length of what it holds,
/// and how the server keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlobRef {
    /// The hash of the file's bytes, which tells two versions apart and
    /// checks what was decrypted.
    pub hash: BlobHash,
    /// Its length in bytes.
    pub size: u64,
    /// The encrypted blob the server keeps of it (ADR 0098). `None` in an
    /// event written before blobs were encrypted, whose file is left out.
    pub seal: Option<BlobSeal>,
}

/// A file encrypted for the Sync server (ADR 0098): the name of the blob the
/// server keeps, and the key that opens it, which only the events that name
/// the blob carry.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlobSeal {
    /// The SHA-256 of the encrypted bytes, which names the blob on the
    /// server.
    pub name: BlobHash,
    /// The blob's own key: the 32 bytes of a `BlobKey`.
    pub key: [u8; HASH_LENGTH],
}

/// Shows the name and never the key.
impl fmt::Debug for BlobSeal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlobSeal")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::{BlobHash, BlobHasher, InvalidBlobHash};

    const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn a_hash_is_the_sha256_of_the_bytes() {
        assert_eq!(BlobHash::of(b"").to_string(), EMPTY);
        assert_eq!(BlobHash::of(b"abc").to_string(), ABC);
    }

    #[test]
    fn pieces_hash_the_same_as_the_whole() {
        let mut hasher = BlobHasher::new();
        hasher.update(b"a");
        hasher.update(b"bc");

        assert_eq!(hasher.finish(), BlobHash::of(b"abc"));
    }

    #[test]
    fn a_hash_reads_back_from_its_hex() {
        let hash: BlobHash = ABC.parse().unwrap();

        assert_eq!(hash, BlobHash::of(b"abc"));
        assert_eq!(hash.as_bytes()[0], 0xba);
        assert_eq!(BlobHash::from_bytes(*hash.as_bytes()), hash);
    }

    #[test]
    fn text_that_isnt_64_lowercase_hex_characters_is_refused() {
        for text in [
            "",
            "ba78",
            &ABC.to_uppercase(),
            &format!("{ABC}0"),
            &format!("g{}", &ABC[1..]),
            &format!("é{}", &ABC[2..]),
        ] {
            assert_eq!(text.parse::<BlobHash>(), Err(InvalidBlobHash), "{text:?}");
        }
    }

    #[test]
    fn hashes_sort_by_their_bytes() {
        let low = BlobHash::from_bytes([0; 32]);
        let high = BlobHash::from_bytes([1; 32]);

        assert!(low < high);
    }
}
