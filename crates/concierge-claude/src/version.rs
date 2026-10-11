//! Which Claude Code releases this crate was checked against.

use std::fmt;
use std::ops::RangeInclusive;
use std::str::FromStr;

/// A Claude Code version, as `claude --version` prints it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CliVersion {
    /// The major version.
    pub major: u32,
    /// The minor version.
    pub minor: u32,
    /// The patch version.
    pub patch: u32,
}

/// The oldest Claude Code release Concierge supports: the first it was
/// checked against. An older one is offered an update.
pub const OLDEST_SUPPORTED: CliVersion = CliVersion::new(2, 1, 290);

/// The releases the protocol was checked against: Claude Code 2.1.29x.
/// Move it when the fixtures and the live smoke test move to a newer CLI.
pub const TESTED_VERSIONS: RangeInclusive<CliVersion> =
    OLDEST_SUPPORTED..=CliVersion::new(2, 1, 299);

impl CliVersion {
    /// The version `major.minor.patch`.
    #[must_use]
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Whether this version is inside [`TESTED_VERSIONS`].
    #[must_use]
    pub fn is_tested(self) -> bool {
        TESTED_VERSIONS.contains(&self)
    }

    /// Whether this version is older than [`OLDEST_SUPPORTED`]. A newer one
    /// that wasn't tested is still supported.
    #[must_use]
    pub fn is_outdated(self) -> bool {
        self < OLDEST_SUPPORTED
    }
}

impl fmt::Display for CliVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Text that doesn't start with a version.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a Claude Code version: {0:?}")]
pub struct ParseVersionError(String);

impl FromStr for CliVersion {
    type Err = ParseVersionError;

    /// Reads `2.1.292 (Claude Code)`, or just `2.1.292`. A pre-release or
    /// build suffix after the patch number is ignored.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = || ParseVersionError(text.to_owned());
        let word = text.split_whitespace().next().ok_or_else(error)?;
        let core = word.split(['-', '+']).next().ok_or_else(error)?;
        let mut parts = core.split('.').map(str::parse::<u32>);
        match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(Ok(major)), Some(Ok(minor)), Some(Ok(patch)), None) => {
                Ok(Self::new(major, minor, patch))
            }
            _ => Err(error()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CliVersion, TESTED_VERSIONS};

    #[test]
    fn the_version_line_of_the_cli_parses() {
        let version: CliVersion = "2.1.292 (Claude Code)\n".parse().unwrap();

        assert_eq!(version, CliVersion::new(2, 1, 292));
        assert_eq!(version.to_string(), "2.1.292");
    }

    #[test]
    fn a_pre_release_suffix_is_ignored() {
        assert_eq!(
            "2.2.0-beta.1".parse::<CliVersion>().unwrap(),
            CliVersion::new(2, 2, 0)
        );
    }

    #[test]
    fn text_that_is_not_a_version_does_not_parse() {
        for text in ["", "Claude Code", "2.1", "2.1.x", "2.1.292.4"] {
            assert!(text.parse::<CliVersion>().is_err(), "{text:?}");
        }
    }

    #[test]
    fn only_the_2_1_29x_releases_count_as_tested() {
        assert!(CliVersion::new(2, 1, 290).is_tested());
        assert!(CliVersion::new(2, 1, 292).is_tested());
        assert!(CliVersion::new(2, 1, 299).is_tested());
        assert!(!CliVersion::new(2, 1, 289).is_tested());
        assert!(!CliVersion::new(2, 1, 300).is_tested());
        assert!(!CliVersion::new(3, 0, 0).is_tested());
        assert_eq!(TESTED_VERSIONS.start().to_string(), "2.1.290");
    }

    #[test]
    fn only_a_version_before_the_oldest_supported_is_outdated() {
        assert!(CliVersion::new(2, 1, 289).is_outdated());
        assert!(CliVersion::new(1, 9, 999).is_outdated());
        assert!(!CliVersion::new(2, 1, 290).is_outdated());
        assert!(!CliVersion::new(2, 2, 0).is_outdated());
    }
}
