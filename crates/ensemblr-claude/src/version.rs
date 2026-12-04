//! Which Claude Code releases this crate was checked against.

use std::ops::RangeInclusive;

use ensemblr_harness::CliVersion;

/// The oldest Claude Code release Concierge supports: the first it was
/// checked against. An older one is offered an update.
pub const OLDEST_SUPPORTED: CliVersion = CliVersion::new(2, 1, 290);

/// The releases the protocol was checked against: Claude Code 2.1.290
/// through 2.1.336. Move it when the fixtures and the live smoke test move to a newer CLI.
pub const TESTED_VERSIONS: RangeInclusive<CliVersion> =
    OLDEST_SUPPORTED..=CliVersion::new(2, 1, 336);

/// Whether `version` is inside [`TESTED_VERSIONS`].
#[must_use]
pub fn is_tested(version: CliVersion) -> bool {
    TESTED_VERSIONS.contains(&version)
}

/// Whether `version` is older than [`OLDEST_SUPPORTED`]. A newer one that
/// wasn't tested is still supported.
#[must_use]
pub fn is_outdated(version: CliVersion) -> bool {
    version < OLDEST_SUPPORTED
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::CliVersion;

    use super::{TESTED_VERSIONS, is_outdated, is_tested};

    /// Checks both edges of the tested Claude Code releases.
    #[test]
    fn only_the_2_1_290_to_336_releases_count_as_tested() {
        assert!(is_tested(CliVersion::new(2, 1, 290)));
        assert!(is_tested(CliVersion::new(2, 1, 299)));
        assert!(is_tested(CliVersion::new(2, 1, 336)));
        assert!(!is_tested(CliVersion::new(2, 1, 289)));
        assert!(!is_tested(CliVersion::new(2, 1, 337)));
        assert!(!is_tested(CliVersion::new(3, 0, 0)));
        assert_eq!(TESTED_VERSIONS.start().to_string(), "2.1.290");
    }

    #[test]
    fn only_a_version_before_the_oldest_supported_is_outdated() {
        assert!(is_outdated(CliVersion::new(2, 1, 289)));
        assert!(is_outdated(CliVersion::new(1, 9, 999)));
        assert!(!is_outdated(CliVersion::new(2, 1, 290)));
        assert!(!is_outdated(CliVersion::new(2, 2, 0)));
    }
}
