//! Compile-failure probes for the build inputs `ensemblr_base::build` reads.
//! The ordinary suite runs them so accepting an unknown present value cannot
//! pass a gate.
use std::path::{Path, PathBuf};
use std::process::Command;

const REFUSAL: &str = "ENSEMBLR_BUILD_CHANNEL must be unset or `release`";

/// The workspace's root, three folders above this crate's.
#[expect(
    clippy::expect_used,
    reason = "a malformed test checkout should fail this compile probe"
)]
fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .expect("ensemblr-core is nested under the workspace")
        .to_owned()
}

/// Checks this crate with the build variables `set` and every other one
/// removed, and asserts that the compiler refuses it with [`REFUSAL`].
#[expect(
    clippy::expect_used,
    reason = "failure to start the compiler should fail this compile probe"
)]
fn rejects(name: &str, set: &[(&str, &str)]) {
    let target = std::env::temp_dir().join(format!(
        "ensemblr-build-identity-{}-{name}",
        std::process::id()
    ));
    let mut check = Command::new(env!("CARGO"));
    check
        .args(["check", "--quiet", "-p", "ensemblr-core", "--lib"])
        .current_dir(workspace())
        .env("CARGO_TARGET_DIR", &target)
        .env_remove("ENSEMBLR_BUILD_CHANNEL")
        .env_remove("ENSEMBLR_BUILD_PACKAGE_MANAGER")
        .envs(set.iter().copied());
    let output = check.output().expect("cargo check starts");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "cargo unexpectedly accepted {set:?}"
    );
    assert!(stderr.contains(REFUSAL), "{stderr}");
    let _cleanup = std::fs::remove_dir_all(target);
}

#[test]
fn an_unknown_channel_fails_the_build() {
    rejects(
        "unknown-channel",
        &[("ENSEMBLR_BUILD_CHANNEL", "unknown-present-value")],
    );
}

#[test]
fn the_dev_channel_no_longer_builds() {
    rejects("dev-channel", &[("ENSEMBLR_BUILD_CHANNEL", "dev")]);
}

#[test]
fn an_unknown_package_manager_fails_the_build() {
    rejects(
        "unknown-package-manager",
        &[
            ("ENSEMBLR_BUILD_CHANNEL", "release"),
            ("ENSEMBLR_BUILD_PACKAGE_MANAGER", "unknown-present-value"),
        ],
    );
}

#[test]
fn a_package_manager_without_a_channel_fails_the_build() {
    rejects(
        "unpaired-package-manager",
        &[("ENSEMBLR_BUILD_PACKAGE_MANAGER", "nix")],
    );
}
