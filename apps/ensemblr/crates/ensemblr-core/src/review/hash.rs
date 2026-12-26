//! What review keys things by: a blob's or a commit's git object id, and a
//! line's hash. Both are stored in events, so neither ever changes its
//! form.

use serde::{Deserialize, Serialize};

/// The text isn't 40 hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a git object id: 40 hex digits")]
pub struct InvalidHash;

/// Writes and reads a newtype over a byte array as hex, two lowercase digits
/// a byte: `Display`, `Debug`, `FromStr` failing with `$error`, and serde as
/// that text.
macro_rules! hex_text {
    ($name:ident, $error:ident) => {
        impl std::fmt::Display for $name {
            /// Writes the hex digits to `f`.
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
            }
        }

        impl std::fmt::Debug for $name {
            /// Writes the type's name around the hex digits to `f`.
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}({self})", stringify!($name))
            }
        }

        impl std::str::FromStr for $name {
            type Err = $error;

            /// Returns the value `text` writes, or the type's error.
            fn from_str(text: &str) -> Result<Self, Self::Err> {
                $crate::review::hash::parse_hex(text)
                    .map(Self)
                    .ok_or($error)
            }
        }

        impl serde::Serialize for $name {
            /// Writes the hex digits through `serializer`.
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            /// Reads the hex digits from `deserializer`; fails on any other text.
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                <String as serde::Deserialize>::deserialize(deserializer)?
                    .parse()
                    .map_err(serde::de::Error::custom)
            }
        }
    };
}

pub(crate) use hex_text;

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

        $crate::review::hash::hex_text!($name, InvalidHash);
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

/// Returns the `N` bytes `text` writes as `2 * N` hex digits of either case,
/// or `None` for any other length or character.
///
/// Each character is checked first: `u8::from_str_radix` alone accepts a
/// leading `+`.
pub(crate) fn parse_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits = text.as_bytes();
    if digits.len() != 2 * N || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut bytes = [0; N];
    let (pairs, _) = digits.as_chunks::<2>();
    for (byte, pair) in bytes.iter_mut().zip(pairs) {
        let pair = std::str::from_utf8(pair).ok()?;
        *byte = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(bytes)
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
            &format!("+1{}", "0".repeat(38)),
        ] {
            assert!(text.parse::<ContentHash>().is_err(), "{text}");
            assert!(text.parse::<CommitId>().is_err(), "{text}");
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
