//! Sizes in the config file, such as `"100 MiB"`.

use std::fmt;
use std::str::FromStr;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer};

/// A number of bytes, written in the config file as a number and a unit:
/// `B`, the decimal `KB`, `MB` and `GB`, or the binary `KiB`, `MiB` and
/// `GiB`. A bare number counts bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ByteSize(u64);

impl ByteSize {
    /// `bytes` bytes.
    #[must_use]
    pub const fn bytes(bytes: u64) -> Self {
        Self(bytes)
    }

    /// `mebibytes` MiB.
    #[must_use]
    pub const fn mebibytes(mebibytes: u64) -> Self {
        Self(mebibytes * (1 << 20))
    }

    /// `gibibytes` GiB.
    #[must_use]
    pub const fn gibibytes(gibibytes: u64) -> Self {
        Self(gibibytes * (1 << 30))
    }

    /// How many bytes.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ByteSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} B", self.0)
    }
}

/// Text that isn't a size.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("\"{0}\" isn't a size: write a number and a unit, such as \"100 MiB\" or \"10 GB\"")]
pub struct InvalidByteSize(String);

impl FromStr for ByteSize {
    type Err = InvalidByteSize;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || InvalidByteSize(text.to_owned());
        let trimmed = text.trim();
        let split = trimmed
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(trimmed.len());
        let (number, unit) = trimmed.split_at(split);
        let number: u64 = number.parse().map_err(|_| invalid())?;
        let multiplier: u64 = match unit.trim() {
            "" | "B" => 1,
            "KB" => 1_000,
            "MB" => 1_000_000,
            "GB" => 1_000_000_000,
            "KiB" => 1 << 10,
            "MiB" => 1 << 20,
            "GiB" => 1 << 30,
            _ => return Err(invalid()),
        };
        number.checked_mul(multiplier).map(Self).ok_or_else(invalid)
    }
}

impl<'de> Deserialize<'de> for ByteSize {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(SizeVisitor)
    }
}

/// Reads a size from a string or a bare number of bytes.
struct SizeVisitor;

impl Visitor<'_> for SizeVisitor {
    type Value = ByteSize;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a size such as \"100 MiB\"")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<ByteSize, E> {
        text.parse().map_err(E::custom)
    }

    fn visit_u64<E: de::Error>(self, bytes: u64) -> Result<ByteSize, E> {
        Ok(ByteSize(bytes))
    }

    fn visit_i64<E: de::Error>(self, bytes: i64) -> Result<ByteSize, E> {
        u64::try_from(bytes)
            .map(ByteSize)
            .map_err(|_| E::custom("a size can't be negative"))
    }
}

#[cfg(test)]
mod tests {
    use super::ByteSize;

    #[test]
    fn sizes_read_in_decimal_and_binary_units() {
        assert_eq!("100 MiB".parse(), Ok(ByteSize::mebibytes(100)));
        assert_eq!("10GiB".parse(), Ok(ByteSize::gibibytes(10)));
        assert_eq!("5 KB".parse(), Ok(ByteSize::bytes(5_000)));
        assert_eq!("2 MB".parse(), Ok(ByteSize::bytes(2_000_000)));
        assert_eq!("3 GB".parse(), Ok(ByteSize::bytes(3_000_000_000)));
        assert_eq!("1 KiB".parse(), Ok(ByteSize::bytes(1024)));
        assert_eq!("512 B".parse(), Ok(ByteSize::bytes(512)));
        assert_eq!(" 512 ".parse(), Ok(ByteSize::bytes(512)));
    }

    #[test]
    fn text_that_isnt_a_size_is_refused() {
        for text in [
            "",
            "MiB",
            "10 mb",
            "1.5 GiB",
            "-1 B",
            "10 TiB",
            "99999999999999 GiB",
        ] {
            assert!(text.parse::<ByteSize>().is_err(), "{text:?} was accepted");
        }
    }

    #[test]
    fn the_refusal_names_the_text() {
        let error = "ten".parse::<ByteSize>().unwrap_err();
        assert!(
            error.to_string().starts_with("\"ten\" isn't a size"),
            "{error}"
        );
    }
}
