//! Compile-failure probes for package build inputs. The ordinary suite
//! runs them so accepting an unknown present value cannot pass a gate.

use std::path::{Path, PathBuf};
use std::process::Command;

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

#[expect(
    clippy::expect_used,
    reason = "failure to start the compiler should fail this compile probe"
)]
fn rejects(variable: &str, expected: &str) {
    let target = std::env::temp_dir().join(format!(
        "ensemblr-build-identity-{}-{}",
        std::process::id(),
        variable.to_ascii_lowercase()
    ));
    let output = Command::new(env!("CARGO"))
        .args(["check", "--quiet", "-p", "ensemblr-core", "--lib"])
        .current_dir(workspace())
        .env("CARGO_TARGET_DIR", &target)
        .env_remove("ENSEMBLR_BUILD_CHANNEL")
        .env_remove("ENSEMBLR_BUILD_PACKAGE_MANAGER")
        .env(variable, "unknown-present-value")
        .output()
        .expect("cargo check starts");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "cargo unexpectedly accepted {variable}"
    );
    assert!(stderr.contains(expected), "{stderr}");
    let _cleanup = std::fs::remove_dir_all(target);
}

#[expect(
    clippy::expect_used,
    reason = "failure to start the compiler should fail this compile probe"
)]
fn rejects_unpaired_package_manager() {
    let target = std::env::temp_dir().join(format!(
        "ensemblr-build-identity-{}-unpaired-package-manager",
        std::process::id()
    ));
    let output = Command::new(env!("CARGO"))
        .args(["check", "--quiet", "-p", "ensemblr-core", "--lib"])
        .current_dir(workspace())
        .env("CARGO_TARGET_DIR", &target)
        .env_remove("ENSEMBLR_BUILD_CHANNEL")
        .env("ENSEMBLR_BUILD_PACKAGE_MANAGER", "nix")
        .output()
        .expect("cargo check starts");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "cargo unexpectedly accepted a package manager without a channel"
    );
    assert!(
        stderr.contains("ENSEMBLR_BUILD_CHANNEL must be set for a packaged build"),
        "{stderr}"
    );
    let _cleanup = std::fs::remove_dir_all(target);
}

#[test]
fn unknown_channel_fails_the_build() {
    rejects("ENSEMBLR_BUILD_CHANNEL", "unknown ENSEMBLR_BUILD_CHANNEL");
}

#[test]
fn unknown_package_manager_fails_the_build() {
    rejects(
        "ENSEMBLR_BUILD_PACKAGE_MANAGER",
        "unknown ENSEMBLR_BUILD_PACKAGE_MANAGER",
    );
}

#[test]
fn a_package_manager_without_a_channel_fails_the_build() {
    rejects_unpaired_package_manager();
}
