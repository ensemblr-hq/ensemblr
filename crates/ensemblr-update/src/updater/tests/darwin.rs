//! The Darwin target: unzipping, the designated requirement, the bundle's
//! identity and the bundle swap.

use std::process::Command;

use super::*;
use crate::mac::MacError;

/// A requirement the fixture bundles (identifier `dev.test.fixture`, signed
/// ad hoc) meet.
const FIXTURE_REQUIREMENT: &str = "identifier \"dev.test.fixture\"";

/// 0.2.6's designated requirement, which only a Developer ID build from team
/// `MSU5X4VMMP` meets.
const DEVELOPER_ID_REQUIREMENT: &str = "identifier \"dev.ensemblr.app\" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] and certificate leaf[field.1.2.840.113635.100.6.1.13] and certificate leaf[subject.OU] = MSU5X4VMMP";

/// An updater for the Darwin arm64 target, its install path an ad-hoc
/// `Ensemblr.app` 0.2.6 saying `one`, requiring `requirement` of a staged
/// bundle, or its own when `None`.
fn updater(folder: &Path, requirement: Option<&str>) -> Updater {
    let installed =
        crate::test_support::fixture_bundle(&folder.join("apps"), "Ensemblr.app", "0.2.6", "one");
    let config = Config::new(
        App::Ensemblr,
        "0.2.6",
        Target::new(Platform::Darwin, Arch::Arm64).expect("shipped"),
        &installed,
        &folder.join("staging"),
    );
    let config = match requirement {
        Some(requirement) => config.with_requirement(requirement),
        None => config,
    };
    fs::create_dir_all(folder.join("staging")).expect("staging");
    fs::set_permissions(folder.join("staging"), fs::Permissions::from_mode(0o700)).unwrap();
    Updater::new(config).expect("updater")
}

/// Zips an `Ensemblr.app` at `version` holding `resource`, the way the
/// release does.
fn zip(folder: &Path, version: &str, resource: &str) -> PathBuf {
    let bundle = crate::test_support::fixture_bundle(
        &folder.join("build"),
        "Ensemblr.app",
        version,
        resource,
    );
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

/// Unpacks a 0.3.0 bundle with `resource` into `updater`'s staging folder
/// and returns what that staged.
fn unpacked(updater: &Updater, folder: &Path, resource: &str) -> Staged {
    let path = updater
        .unpack(&zip(folder, "0.3.0", resource), "", "0.3.0")
        .expect("unpacked");
    Staged {
        version: "0.3.0".to_owned(),
        path,
    }
}

#[test]
fn a_zipped_bundle_that_meets_the_requirement_and_the_release_is_unpacked_and_swapped_in() {
    let folder = tempfile::tempdir().expect("scratch folder");
    let updater = updater(folder.path(), Some(FIXTURE_REQUIREMENT));
    let staged = unpacked(&updater, folder.path(), "two");
    let executable = Path::new("Contents/MacOS/ensemblr-daemon");
    for part in [Path::new(""), executable] {
        fs::set_permissions(staged.path.join(part), fs::Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(
            updater.config.install_path.join(part),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    assert!(staged.path.ends_with("unpacked/0.3.0/Ensemblr.app"));
    let installed = install_fixture(&updater, &staged).expect("installed");
    let data = |bundle: &Path| text(&bundle.join("Contents/Resources/data.txt"));
    assert_eq!(data(&updater.config.install_path), "two");
    assert_eq!(data(&installed.marker.incoming), "one");
    for part in [Path::new(""), executable] {
        assert_eq!(
            fs::metadata(updater.config.install_path.join(part))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
        assert_eq!(
            fs::metadata(installed.marker.incoming.join(part))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
    }
}

#[test]
fn an_ad_hoc_bundle_is_rejected_by_a_developer_id_requirement() {
    let folder = tempfile::tempdir().expect("scratch folder");
    let updater = updater(folder.path(), Some(DEVELOPER_ID_REQUIREMENT));
    let result = updater.unpack(&zip(folder.path(), "0.3.0", "two"), "", "0.3.0");
    assert!(
        matches!(result, Err(UpdateError::Mac(MacError::Rejected(_)))),
        "{result:?}"
    );
}

#[test]
fn the_running_apps_own_requirement_rejects_a_different_ad_hoc_bundle() {
    let folder = tempfile::tempdir().expect("scratch folder");
    let updater = updater(folder.path(), None);
    let result = updater.unpack(&zip(folder.path(), "0.3.0", "two"), "", "0.3.0");
    assert!(matches!(result, Err(UpdateError::Mac(_))), "{result:?}");
}

#[test]
fn a_bundle_that_is_not_the_releases_version_is_refused() {
    let folder = tempfile::tempdir().expect("scratch folder");
    let updater = updater(folder.path(), Some(FIXTURE_REQUIREMENT));
    let result = updater.unpack(&zip(folder.path(), "0.9.9", "two"), "", "0.3.0");
    assert!(
        matches!(
            result,
            Err(UpdateError::Mac(MacError::Identity {
                key: "CFBundleShortVersionString",
                ..
            }))
        ),
        "{result:?}"
    );
}

#[test]
fn a_bundle_of_another_app_than_the_running_one_is_refused() {
    let folder = tempfile::tempdir().expect("scratch folder");
    let updater = updater(folder.path(), Some(FIXTURE_REQUIREMENT));
    let renamed = Command::new("/usr/bin/plutil")
        .args([
            "-replace",
            "CFBundleIdentifier",
            "-string",
            "dev.ensemblr.concierge",
        ])
        .arg(updater.config.install_path.join("Contents/Info.plist"))
        .status()
        .expect("plutil runs");
    assert!(renamed.success());
    let result = updater.unpack(&zip(folder.path(), "0.3.0", "two"), "", "0.3.0");
    assert!(
        matches!(
            result,
            Err(UpdateError::Mac(MacError::Identity {
                key: "CFBundleIdentifier",
                ..
            }))
        ),
        "{result:?}"
    );
}

#[test]
fn a_staged_bundle_altered_after_unpacking_fails_the_check_at_install() {
    let folder = tempfile::tempdir().expect("scratch folder");
    let updater = updater(folder.path(), Some(FIXTURE_REQUIREMENT));
    let staged = unpacked(&updater, folder.path(), "two");
    fs::write(staged.path.join("Contents/Resources/data.txt"), "tampered").expect("tampered");
    let result = install_fixture(&updater, &staged);
    assert!(
        matches!(result, Err(UpdateError::Mac(MacError::Rejected(_)))),
        "{result:?}"
    );
    assert!(
        marker::read(&updater.layout.marker())
            .expect("read")
            .is_none()
    );
}

#[test]
fn modifying_a_backup_resource_invalidates_its_signature_before_restore() {
    let folder = tempfile::tempdir().unwrap();
    let updater = updater(folder.path(), Some(FIXTURE_REQUIREMENT));
    let installed = install_fixture(&updater, &unpacked(&updater, folder.path(), "two")).unwrap();
    let path = &installed.marker.incoming;
    fs::write(path.join("Contents/Resources/data.txt"), "tampered").unwrap();
    assert!(installed.matches_backup(path).unwrap());
    let lock = installed.layout.lock().unwrap();
    let result = installed.verify_backup(&lock, |_| {
        panic!("a changed signature must fail before launch")
    });
    assert!(matches!(
        result,
        Err(UpdateError::Mac(MacError::Rejected(_)))
    ));
    assert!(installed.matches_candidate().unwrap());
}
