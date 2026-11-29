//! The Darwin target: unzipping, the designated requirement and the bundle swap.

use super::*;
use std::process::Command;

/// A requirement the fixture bundles (identifier `dev.test.fixture`,
/// signed ad hoc) meet.
const FIXTURE_REQUIREMENT: &str = "identifier \"dev.test.fixture\"";

/// 0.2.6's designated requirement, which only a Developer ID build from
/// team `MSU5X4VMMP` meets.
const DEVELOPER_ID_REQUIREMENT: &str = "identifier \"dev.ensemblr.app\" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] and certificate leaf[field.1.2.840.113635.100.6.1.13] and certificate leaf[subject.OU] = MSU5X4VMMP";

/// An updater for the Darwin arm64 target, its install path an ad-hoc
/// `Ensemblr.app` saying `one`, requiring `requirement`.
fn updater(folder: &Path, requirement: &str) -> Updater {
    let installed =
        crate::test_support::fixture_bundle(&folder.join("apps"), "Ensemblr.app", "one");
    let mut config = Config::new(
        App::Ensemblr,
        "0.2.6",
        Target::new(Platform::Darwin, Arch::Arm64).expect("shipped"),
        &installed,
        &folder.join("staging"),
    );
    config.requirement = Some(requirement.to_owned());
    Updater::new(config).expect("updater")
}

/// Zips a bundle holding `resource` the way the release does.
fn zip(folder: &Path, resource: &str) -> PathBuf {
    let bundle =
        crate::test_support::fixture_bundle(&folder.join("build"), "Ensemblr.app", resource);
    let zip = folder.join("Ensemblr-0.3.0-darwin-arm64.zip");
    let status = Command::new("/usr/bin/ditto")
        .args(["-c", "-k", "--keepParent"])
        .arg(&bundle)
        .arg(&zip)
        .status()
        .expect("ditto runs");
    assert!(status.success());
    zip
}

#[test]
fn a_zipped_bundle_that_meets_the_requirement_is_unpacked_and_swapped_in() {
    let folder = tempfile::tempdir().expect("scratch folder");
    let updater = updater(folder.path(), FIXTURE_REQUIREMENT);
    fs::create_dir_all(folder.path().join("staging")).expect("staging");
    let staged_path = updater
        .unpack(&zip(folder.path(), "two"), "0.3.0")
        .expect("unpacked");
    assert!(staged_path.ends_with("unpacked/0.3.0/Ensemblr.app"));
    let staged = Staged {
        version: "0.3.0".to_owned(),
        path: staged_path,
    };
    let installed = updater.install(&staged, Vec::new()).expect("installed");
    let data = |bundle: &Path| text(&bundle.join("Contents/Resources/data.txt"));
    assert_eq!(data(&updater.config.install_path), "two");
    assert_eq!(data(&installed.backup), "one");
}

#[test]
fn an_ad_hoc_bundle_is_rejected_by_a_developer_id_requirement() {
    let folder = tempfile::tempdir().expect("scratch folder");
    let updater = updater(folder.path(), DEVELOPER_ID_REQUIREMENT);
    fs::create_dir_all(folder.path().join("staging")).expect("staging");
    let result = updater.unpack(&zip(folder.path(), "two"), "0.3.0");
    assert!(
        matches!(
            result,
            Err(UpdateError::Mac(crate::mac::MacError::Rejected(_)))
        ),
        "{result:?}"
    );
}

#[test]
fn the_running_apps_own_requirement_rejects_a_different_ad_hoc_bundle() {
    let folder = tempfile::tempdir().expect("scratch folder");
    let mut updater = updater(folder.path(), FIXTURE_REQUIREMENT);
    updater.config.requirement = None;
    fs::create_dir_all(folder.path().join("staging")).expect("staging");
    let result = updater.unpack(&zip(folder.path(), "two"), "0.3.0");
    assert!(matches!(result, Err(UpdateError::Mac(_))), "{result:?}");
}
