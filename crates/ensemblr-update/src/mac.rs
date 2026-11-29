//! macOS: unpacking the update zip the way the release packed it, and
//! checking the staged bundle against the running app's designated
//! requirement, the check Squirrel makes (ADR 0220).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use core_foundation::url::CFURL;
use security_framework::os::macos::code_signing::{Flags, SecRequirement, SecStaticCode};

use crate::requirement::parse_designated_requirement;

/// The system's `ditto`, which keeps symlinks, modes and extended attributes
/// that other unzippers drop.
const DITTO: &str = "/usr/bin/ditto";

/// The system's `codesign`.
const CODESIGN: &str = "/usr/bin/codesign";

/// What unpacking or checking a bundle fails with.
#[derive(Debug, thiserror::Error)]
pub enum MacError {
    /// `ditto` or `codesign` couldn't run, or the folder couldn't be read.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// `ditto` ran and failed.
    #[error("ditto failed: {0}")]
    Ditto(String),
    /// The zip doesn't hold exactly the app's bundle at its top level.
    #[error("the zip does not hold exactly {expected} at its top level")]
    Layout {
        /// The bundle's name.
        expected: String,
    },
    /// The running app's designated requirement couldn't be read, which a
    /// copy signed ad hoc or not at all can't give.
    #[error("couldn't read the running app's designated requirement: {0}")]
    NoRequirement(String),
    /// The requirement text isn't one.
    #[error("not a code requirement: {0}")]
    BadRequirement(String),
    /// The bundle is unsigned, altered, or doesn't meet the requirement.
    #[error("the bundle does not meet the requirement: {0}")]
    Rejected(String),
}

/// Unpacks `zip` into the empty folder `into` with `ditto -x -k`.
///
/// # Errors
///
/// [`MacError::Ditto`] with `ditto`'s message when it fails, and
/// [`MacError::Io`] when it can't run.
pub fn unzip(zip: &Path, into: &Path) -> Result<(), MacError> {
    let output = Command::new(DITTO)
        .args(["-x", "-k"])
        .arg(zip)
        .arg(into)
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(MacError::Ditto(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ))
    }
}

/// Finds the bundle `unzip` made in `folder`, which must hold exactly one
/// entry, a directory named `expected`.
///
/// # Errors
///
/// [`MacError::Layout`] when anything else is there.
pub fn find_bundle(folder: &Path, expected: &str) -> Result<PathBuf, MacError> {
    let layout = || MacError::Layout {
        expected: expected.to_owned(),
    };
    let mut entries = fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()?;
    let entry = entries
        .pop()
        .filter(|_| entries.is_empty())
        .ok_or_else(layout)?;
    if entry.file_name() != expected || !entry.file_type()?.is_dir() {
        return Err(layout());
    }
    Ok(entry.path())
}

/// Reads `bundle`'s designated requirement with `codesign -d -r-`.
///
/// # Errors
///
/// [`MacError::NoRequirement`] when `codesign` fails or prints none, and
/// [`MacError::Io`] when it can't run.
pub fn designated_requirement(bundle: &Path) -> Result<String, MacError> {
    let output = Command::new(CODESIGN)
        .args(["-d", "-r-"])
        .arg(bundle)
        .output()?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if !output.status.success() {
        return Err(MacError::NoRequirement(text.trim().to_owned()));
    }
    parse_designated_requirement(&text)
        .ok_or_else(|| MacError::NoRequirement(text.trim().to_owned()))
}

/// Checks that `bundle` is validly signed, nested code included, and meets
/// `requirement`, through Security.framework.
///
/// # Errors
///
/// [`MacError::BadRequirement`] when `requirement` doesn't parse, and
/// [`MacError::Rejected`] when the bundle fails the check or can't be read.
pub fn check_requirement(bundle: &Path, requirement: &str) -> Result<(), MacError> {
    let requirement: SecRequirement =
        requirement
            .parse()
            .map_err(|error: security_framework::base::Error| {
                MacError::BadRequirement(error.to_string())
            })?;
    let url = CFURL::from_path(bundle, true)
        .ok_or_else(|| MacError::Rejected(format!("{} is not a usable path", bundle.display())))?;
    let code = SecStaticCode::from_path(&url, Flags::NONE)
        .map_err(|error| MacError::Rejected(error.to_string()))?;
    code.check_validity(
        Flags::CHECK_ALL_ARCHITECTURES | Flags::CHECK_NESTED_CODE | Flags::STRICT_VALIDATE,
        &requirement,
    )
    .map_err(|error| MacError::Rejected(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0.2.6's designated requirement, which only a Developer ID build from
    /// team `MSU5X4VMMP` meets.
    const DEVELOPER_ID_REQUIREMENT: &str = "identifier \"dev.ensemblr.app\" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] and certificate leaf[field.1.2.840.113635.100.6.1.13] and certificate leaf[subject.OU] = MSU5X4VMMP";

    /// Builds `Fixture.app` in `folder`, signed ad hoc, with `resource` in it.
    fn fixture_bundle(folder: &Path, resource: &str) -> PathBuf {
        crate::test_support::fixture_bundle(folder, "Fixture.app", resource)
    }

    #[test]
    fn a_bundle_meets_its_own_designated_requirement() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let bundle = fixture_bundle(folder.path(), "one");
        let requirement = designated_requirement(&bundle).expect("requirement");
        assert_eq!(check_requirement(&bundle, &requirement).ok(), Some(()));
    }

    #[test]
    fn an_ad_hoc_bundle_is_rejected_by_a_developer_id_requirement() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let bundle = fixture_bundle(folder.path(), "one");
        assert!(matches!(
            check_requirement(&bundle, DEVELOPER_ID_REQUIREMENT),
            Err(MacError::Rejected(_))
        ));
    }

    #[test]
    fn another_bundle_does_not_meet_the_requirement_of_the_running_one() {
        let running_folder = tempfile::tempdir().expect("scratch folder");
        let running = fixture_bundle(running_folder.path(), "one");
        let staged_folder = tempfile::tempdir().expect("scratch folder");
        let staged = fixture_bundle(staged_folder.path(), "two");
        let requirement = designated_requirement(&running).expect("requirement");
        assert!(matches!(
            check_requirement(&staged, &requirement),
            Err(MacError::Rejected(_))
        ));
    }

    #[test]
    fn a_bundle_altered_after_signing_is_rejected() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let bundle = fixture_bundle(folder.path(), "one");
        let requirement = designated_requirement(&bundle).expect("requirement");
        fs::write(bundle.join("Contents/Resources/data.txt"), "tampered").expect("write");
        assert!(matches!(
            check_requirement(&bundle, &requirement),
            Err(MacError::Rejected(_))
        ));
    }

    #[test]
    fn nonsense_is_not_a_requirement() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let bundle = fixture_bundle(folder.path(), "one");
        assert!(matches!(
            check_requirement(&bundle, "this is (not a requirement"),
            Err(MacError::BadRequirement(_))
        ));
    }

    #[test]
    fn an_unzipped_bundle_keeps_its_symlinks_and_its_signature() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let bundle = fixture_bundle(folder.path(), "one");
        let zip = folder.path().join("Fixture.zip");
        let packed = Command::new(DITTO)
            .args(["-c", "-k", "--keepParent"])
            .arg(&bundle)
            .arg(&zip)
            .output()
            .expect("ditto runs");
        assert!(packed.status.success(), "{packed:?}");
        let out = folder.path().join("out");
        fs::create_dir(&out).expect("out");
        unzip(&zip, &out).expect("unzipped");
        let unpacked = find_bundle(&out, "Fixture.app").expect("bundle");
        let link =
            fs::symlink_metadata(unpacked.join("Contents/Resources/alias.txt")).expect("alias");
        assert!(link.file_type().is_symlink());
        let requirement = designated_requirement(&bundle).expect("requirement");
        assert_eq!(check_requirement(&unpacked, &requirement).ok(), Some(()));
    }

    #[test]
    fn a_zip_with_anything_else_at_its_top_level_is_refused() {
        let folder = tempfile::tempdir().expect("scratch folder");
        fs::create_dir(folder.path().join("Other.app")).expect("other");
        assert!(matches!(
            find_bundle(folder.path(), "Fixture.app"),
            Err(MacError::Layout { .. })
        ));
        fs::create_dir(folder.path().join("Fixture.app")).expect("fixture");
        assert!(matches!(
            find_bundle(folder.path(), "Fixture.app"),
            Err(MacError::Layout { .. })
        ));
        let empty = tempfile::tempdir().expect("scratch folder");
        assert!(matches!(
            find_bundle(empty.path(), "Fixture.app"),
            Err(MacError::Layout { .. })
        ));
    }
}
