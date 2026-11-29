//! Strict versions, and the one question the updater asks of two of them.

use std::cmp::Ordering;

use semver::Version;

/// A version string that isn't strict semver.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{text}` is not a version: {reason}")]
pub struct VersionError {
    text: String,
    reason: String,
}

/// Reads `text` as a semantic version with nothing around it: no leading `v`,
/// no spaces, no missing parts.
///
/// # Errors
///
/// [`VersionError`] when `text` isn't exactly `MAJOR.MINOR.PATCH` with
/// optional pre-release and build parts.
pub fn parse(text: &str) -> Result<Version, VersionError> {
    Version::parse(text).map_err(|error| VersionError {
        text: text.to_owned(),
        reason: error.to_string(),
    })
}

/// Reads a release's tag, `v` and then a strict version, and returns the
/// version.
///
/// # Errors
///
/// [`VersionError`] when the tag doesn't start with `v` or what follows isn't
/// strict.
pub fn parse_tag(tag: &str) -> Result<Version, VersionError> {
    match tag.strip_prefix('v') {
        Some(rest) => parse(rest),
        None => Err(VersionError {
            text: tag.to_owned(),
            reason: "a release tag starts with `v`".to_owned(),
        }),
    }
}

/// Whether `candidate` is strictly newer than `current` by semver
/// precedence. An equal version and a downgrade are both `false`, and build
/// metadata never makes a version newer.
#[must_use]
pub fn is_newer(candidate: &Version, current: &Version) -> bool {
    candidate.cmp_precedence(current) == Ordering::Greater
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads a version the test knows is strict.
    fn v(text: &str) -> Version {
        parse(text).expect("strict version")
    }

    #[test]
    fn a_higher_version_is_an_update() {
        assert!(is_newer(&v("0.3.0"), &v("0.2.6")));
        assert!(is_newer(&v("0.10.0"), &v("0.9.9")));
        assert!(is_newer(&v("1.0.0"), &v("1.0.0-rc.1")));
    }

    #[test]
    fn an_equal_version_is_no_update() {
        assert!(!is_newer(&v("0.3.0"), &v("0.3.0")));
        assert!(!is_newer(&v("0.3.0+build.7"), &v("0.3.0")));
        assert!(!is_newer(&v("0.3.0"), &v("0.3.0+build.7")));
    }

    #[test]
    fn a_downgrade_is_no_update() {
        assert!(!is_newer(&v("0.2.6"), &v("0.3.0")));
        assert!(!is_newer(&v("0.3.0-nightly.1"), &v("0.3.0")));
    }

    #[test]
    fn loose_versions_are_refused() {
        for text in ["", "v0.3.0", " 0.3.0", "0.3", "0.3.0 ", "latest", "0.3.x"] {
            assert!(parse(text).is_err(), "{text:?} should be refused");
        }
    }

    #[test]
    fn a_tag_needs_its_v() {
        assert_eq!(parse_tag("v0.3.0"), Ok(v("0.3.0")));
        assert!(parse_tag("0.3.0").is_err());
        assert!(parse_tag("nightly").is_err());
        assert!(parse_tag("vv0.3.0").is_err());
    }
}
