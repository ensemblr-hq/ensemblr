//! What review keys things by: a blob's or a commit's git object id, and a
//! line's hash. Both are stored in events, so neither ever changes its
//! form.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The text isn't 40 hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a git object id: 40 hex digits")]
pub struct InvalidHash;

/// A git SHA-1 object id type, spelled as its 40 lowercase hex digits.
macro_rules! object_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name([u8; 20]);

        impl $name {
            /// The id with these bytes.
            #[must_use]
            pub const fn from_bytes(bytes: [u8; 20]) -> Self {
                Self(bytes)
            }

            /// Its bytes.
            #[must_use]
            pub const fn as_bytes(&self) -> &[u8; 20] {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({self})", stringify!($name))
            }
        }

        impl FromStr for $name {
            type Err = InvalidHash;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                parse_hex(text).map(Self)
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                String::deserialize(deserializer)?
                    .parse()
                    .map_err(serde::de::Error::custom)
            }
        }
    };
}

object_id! {
    /// What a file's content is: the git blob id of its bytes after git's
    /// worktree-to-repository conversion, so "the worktree equals the base"
    /// and a Viewed mark compare as git does.
    ContentHash
}

object_id! {
    /// A commit.
    CommitId
}

/// Returns the 20 bytes `text` writes as 40 hex digits.
///
/// # Errors
///
/// [`InvalidHash`] for any other length or character. Each character is
/// checked first: `u8::from_str_radix` alone accepts a leading `+`.
fn parse_hex(text: &str) -> Result<[u8; 20], InvalidHash> {
    let digits = text.as_bytes();
    if digits.len() != 40 || !digits.iter().all(u8::is_ascii_hexdigit) {
        return Err(InvalidHash);
    }
    let mut bytes = [0; 20];
    let (pairs, _) = digits.as_chunks::<2>();
    for (byte, pair) in bytes.iter_mut().zip(pairs) {
        let pair = std::str::from_utf8(pair).map_err(|_| InvalidHash)?;
        *byte = u8::from_str_radix(pair, 16).map_err(|_| InvalidHash)?;
    }
    Ok(bytes)
}

/// A line's hash, which relocates a Review comment: FNV-1a, 64 bits, of
/// the line with its trailing whitespace trimmed, so a line whose ending
/// alone changed still matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LineHash(pub u64);

impl LineHash {
    /// The hash of `line`.
    #[must_use]
    pub fn of(line: &str) -> Self {
        const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
        const PRIME: u64 = 0x0100_0000_01b3;
        Self(line.trim_end().bytes().fold(OFFSET, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(PRIME)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::{CommitId, ContentHash, LineHash};

    const HEX: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";

    #[test]
    fn an_object_id_is_its_hex() {
        let hash: ContentHash = HEX.parse().unwrap();

        assert_eq!(hash.to_string(), HEX);
        assert_eq!(serde_json::to_string(&hash).unwrap(), format!("\"{HEX}\""));
        assert_eq!(
            serde_json::from_str::<CommitId>(&format!("\"{HEX}\""))
                .unwrap()
                .as_bytes(),
            hash.as_bytes()
        );
    }

    #[test]
    fn what_isnt_forty_hex_digits_is_refused() {
        for text in [
            "",
            "e69d",
            &HEX.to_uppercase()[..39],
            &format!("{HEX}0"),
            &"zz".repeat(20),
        ] {
            assert!(text.parse::<ContentHash>().is_err(), "{text}");
        }
    }

    #[test]
    fn a_line_hash_is_fnv1a_of_the_line_without_its_trailing_whitespace() {
        assert_eq!(LineHash::of(""), LineHash(0xcbf2_9ce4_8422_2325));
        assert_eq!(LineHash::of("a"), LineHash(0xaf63_dc4c_8601_ec8c));
        assert_eq!(LineHash::of("a \t\r"), LineHash::of("a"));
        assert_ne!(LineHash::of(" a"), LineHash::of("a"));
    }
}
