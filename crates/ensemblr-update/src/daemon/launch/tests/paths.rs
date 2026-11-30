//! Launch environments carried across updates and rollback.

use super::*;

/// The watchdog transports each app's resolved paths to both copies.
#[test]
fn standalone_relaunch_carries_custom_paths_in_both_directions() {
    for (app, prefix) in [(App::Ensemblr, "ENSEMBLR"), (App::Concierge, "CONCIERGE")] {
        let host = Fake::new().with_var("INVOCATION_ID", "systemd");
        let env = [
            (
                format!("{prefix}_CONFIG_DIR").into(),
                "/custom/config".into(),
            ),
            (format!("{prefix}_DATA_DIR").into(), "/custom/data".into()),
            (format!("{prefix}_SOCKET").into(), "/custom/socket".into()),
        ];
        let mut args = Vec::new();
        environment::write(&mut args, &env);
        let recovered = environment::read(app, &mut args.into_iter()).unwrap();
        for unit in ["candidate", "restored"] {
            start::start_daemon(&host, unit, &IMAGE.into(), &[], &recovered).unwrap();
        }
        for command in host.calls() {
            assert!(command.contains(&format!("--setenv={prefix}_CONFIG_DIR=/custom/config")));
            assert!(command.contains(&format!("--setenv={prefix}_DATA_DIR=/custom/data")));
            assert!(command.contains(&format!("--setenv={prefix}_SOCKET=/custom/socket")));
        }
    }
}

/// A displaced candidate hands over, and a fresh copy of the same version can serve.
#[test]
fn late_candidate_hands_over_but_same_version_reinstall_starts() {
    let directory = tempfile::tempdir().unwrap();
    let active = directory.path().join("App");
    let staging = directory.path().join(".App.updates");
    let target = Target::new(Platform::Linux, crate::Arch::X64).unwrap();
    fs::write(&active, "candidate").unwrap();
    let mut installation = Installation::new(Config::new(
        App::Ensemblr,
        "0.3.0",
        target,
        &active,
        &staging,
    ));
    installation.running_inode = Some(marker::inode(&active).unwrap());
    fs::rename(&active, directory.path().join("candidate")).unwrap();
    fs::write(&active, "restored").unwrap();
    assert!(installation.stale_image());
    fs::rename(&active, directory.path().join("original")).unwrap();
    fs::write(&active, "reinstalled candidate").unwrap();
    installation.running_inode = Some(marker::inode(&active).unwrap());
    assert!(!installation.stale_image());
}
