//! Compile-failure probes for the build inputs `ensemblr_base::build` reads.
//! The ordinary suite runs them so accepting an unknown present value cannot
//! pass a gate. Also checks which places installed and scratch builds can use.
use std::path::{Path, PathBuf};
use std::process::Command;

use ensemblr_core::paths::{Env, Isolation, Places, Platform, forbidden, resolve, resolve_for};
use ensemblr_core::product::{Channel, Product};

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

/// Installed Linux defaults for the path-protection tests.
fn installed_env() -> Env {
    Env {
        home: Some("/h".into()),
        xdg_runtime_dir: Some("/run/user/1000".into()),
        ..Env::default()
    }
}

/// Each platform uses one short, UID-scoped socket for the checkout across shells.
#[test]
fn developer_socket_is_stable_across_shells() {
    for platform in [Platform::Linux, Platform::Macos] {
        let sockets = ["/tmp/nix-shell.new", "/tmp/custom"].map(|tmpdir| {
            let env = Env::from_vars(Channel::Release, |name| match name {
                "HOME" => Some("/h".into()),
                "TMPDIR" => Some(tmpdir.into()),
                _ => None,
            });
            resolve_for(&env, platform, Product::development())
                .unwrap()
                .socket
        });
        assert_eq!(sockets[0], sockets[1]);
        let socket = sockets[0].to_str().unwrap();
        let uid = rustix::process::getuid().as_raw();
        assert!(
            socket.starts_with(&format!("/tmp/ensemblr-local-{uid}-")),
            "{socket}"
        );
        assert!(
            socket.ends_with("/daemon.sock") && socket.len() < 104,
            "{socket}"
        );
    }
}

/// Scratch places protect both Linux runtime directories when `XDG_RUNTIME_DIR` is set.
#[cfg(target_os = "linux")]
#[test]
fn scratch_protects_both_linux_runtime_directories() {
    let env = Env::from_vars(Channel::Release, |name| {
        (name == "HOME").then(|| "/h".into())
    });
    let uid = rustix::process::getuid().as_raw();
    let conventional = PathBuf::from(format!("/run/user/{uid}/ensemblr/daemon.sock"));
    let custom = PathBuf::from("/custom/runtime/ensemblr/daemon.sock");
    let custom_env = Env {
        xdg_runtime_dir: Some("/custom/runtime".into()),
        ..env.clone()
    };
    for (env, socket) in [
        (&env, conventional.clone()),
        (&custom_env, conventional),
        (&custom_env, custom),
    ] {
        let places = Places {
            socket: socket.clone(),
            ..Places::under(Path::new("/scratch"))
        };
        assert_eq!(
            forbidden(&places, Path::new("/h"), &Isolation::scratch(env)),
            Some(socket)
        );
    }
}

/// Custom XDG config, data and runtime dirs and the 0.2 installer dir stay protected.
#[test]
fn scratch_protects_custom_xdg_places() {
    let env = Env {
        home: Some("/h".into()),
        xdg_config_home: Some("/config".into()),
        xdg_data_home: Some("/data".into()),
        xdg_runtime_dir: Some("/runtime".into()),
        ..Env::default()
    };
    let installed = resolve(&env, Platform::Linux, Channel::Release).unwrap();
    for path in [
        installed.config_dir,
        installed.socket,
        "/data/dev.ensemblr.app".into(),
        "/data/ensemblr".into(),
    ] {
        let places = Places {
            socket: path.clone(),
            ..Places::under(Path::new("/scratch"))
        };
        assert_eq!(
            forbidden(&places, Path::new("/h"), &Isolation::scratch(&env)),
            Some(path)
        );
    }
}

/// The installed build can use its own defaults, which stay off Concierge.
#[test]
fn the_defaults_touch_nothing_of_concierge_and_an_installed_app_may_use_its_own() {
    for platform in [Platform::Linux, Platform::Macos] {
        let places = resolve(&installed_env(), platform, Channel::Release).unwrap();

        assert_eq!(
            forbidden(&places, Path::new("/h"), &Isolation::Installed),
            None,
            "{platform:?}"
        );
        for place in [
            &places.root,
            &places.config_dir,
            &places.data_dir,
            &places.socket,
        ] {
            assert!(!place.starts_with("/h/.config/concierge"), "{place:?}");
        }
    }
}

/// A checkout can use a temporary directory outside either installed app's places.
#[test]
fn a_scratch_run_under_a_temporary_directory_is_free() {
    let places = Places::under(Path::new("/tmp/e"));
    for env in [installed_env(), Env::default()] {
        assert_eq!(
            forbidden(&places, Path::new("/h"), &Isolation::scratch(&env)),
            None
        );
    }
}

/// The installed default places are forbidden to a scratch build.
#[test]
fn a_scratch_run_may_not_use_the_installed_apps_defaults() {
    for platform in [Platform::Linux, Platform::Macos] {
        let places = resolve(&installed_env(), platform, Channel::Release).unwrap();
        let isolation = Isolation::scratch(&installed_env());

        let refused = forbidden(&places, Path::new("/h"), &isolation);

        assert!(refused.is_some(), "{platform:?}");
    }
}

/// Only installed builds may use the installed daemon’s Linux socket.
#[test]
fn a_scratch_run_may_not_use_the_installed_daemons_socket() {
    let places = Places {
        socket: "/run/user/1000/ensemblr/daemon.sock".into(),
        ..Places::under(Path::new("/tmp/e"))
    };

    assert_eq!(
        forbidden(
            &places,
            Path::new("/h"),
            &Isolation::scratch(&installed_env())
        ),
        Some(PathBuf::from("/run/user/1000/ensemblr/daemon.sock"))
    );
    assert_eq!(
        forbidden(&places, Path::new("/h"), &Isolation::Installed),
        None
    );
}

/// Control discovery uses the same private directory as the daemon socket.
#[test]
fn the_control_file_sits_beside_the_socket() {
    let linux = resolve(&installed_env(), Platform::Linux, Channel::Release).unwrap();
    assert_eq!(
        linux.control_file(),
        Path::new("/run/user/1000/ensemblr/control.json")
    );
    assert_eq!(
        Places::under(Path::new("/tmp/e")).control_file(),
        Path::new("/tmp/e/run/control.json")
    );
}
