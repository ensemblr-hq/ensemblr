use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use super::*;

const ENV_FIXTURE: &str = "ENSEMBLR_IMAGE_OVERRIDE_TEST_PATH";

/// Verifies the production exec drops an inherited descriptor without dropping stdio.
#[test]
fn exec_does_not_pass_inherited_descriptors() {
    let scratch = crate::test_support::private_tempdir();
    let image = scratch.path().join("replacement");
    fixture(&image, "test ! -e /dev/fd/9 && printf 'stdio still open'");
    let output = Command::new("/bin/sh")
        .args(["-c", "exec 9</dev/null; exec \"$@\"", "fixture"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "daemon::exec::tests::exec_descriptor_child",
            "--nocapture",
        ])
        .env("ENSEMBLR_TEST_REPLACEMENT", &image)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("stdio still open"));
}

/// Takes the production replacement path for the descriptor fixture.
#[test]
fn exec_descriptor_child() {
    if let Some(path) = std::env::var_os("ENSEMBLR_TEST_REPLACEMENT") {
        assert!(Path::new("/dev/fd/9").exists());
        panic!("{}", Launch::Binary(path.into()).exec());
    }
}

#[test]
fn a_subprocess_with_a_decoy_target_self_checks_the_requested_copy() {
    let scratch = crate::test_support::private_tempdir();
    let image = scratch.path().join("AppImage");
    fixture(
        &image,
        "if [ -n \"${TARGET_APPIMAGE-}\" ]; then exec \"$TARGET_APPIMAGE\"; fi\nprintf installed",
    );
    let decoy = scratch.path().join("decoy");
    fixture(&decoy, "printf decoy");
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "daemon::exec::tests::check_fixture_child",
            "--nocapture",
        ])
        .env(ENV_FIXTURE, &image)
        .env("TARGET_APPIMAGE", &decoy)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn check_fixture_child() {
    if let Some(path) = std::env::var_os(ENV_FIXTURE) {
        let path = PathBuf::from(path);
        assert_eq!(Launch::Image(path).self_check().unwrap(), b"installed");
    }
}

#[test]
fn a_self_check_failure_or_hang_returns_an_error() {
    let scratch = crate::test_support::private_tempdir();
    let binary = scratch.path().join("daemon");
    fixture(&binary, "exit 9");
    let launch = Launch::Binary(binary.clone());
    assert!(launch.self_check().is_err());
    fixture(&binary, "exec sleep 5");
    let error = launch
        .self_check_for(Duration::from_millis(60))
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

/// Bounds output without letting a full pipe turn into a candidate timeout.
#[test]
fn report_capture_bounds_a_stream_larger_than_the_pipe() {
    let scratch = crate::test_support::private_tempdir();
    let binary = scratch.path().join("daemon");
    fixture(&binary, "exec head -c 1048576 /dev/zero");
    let error = Launch::Binary(binary)
        .self_check_for(crate::test_support::PATIENCE)
        .unwrap_err();
    assert!(crate::inspect::check_setup_failed(&error));
}

/// Keeps the report bytes already collected when the pipe would block.
#[test]
fn report_capture_keeps_writes_separated_by_a_pause() {
    let scratch = crate::test_support::private_tempdir();
    let binary = scratch.path().join("daemon");
    fixture(&binary, "printf first; sleep 0.1; printf second");
    assert_eq!(Launch::Binary(binary).self_check().unwrap(), b"firstsecond");
}

/// A descendant holding the output pipe cannot delay the direct child's report.
#[test]
fn report_capture_finishes_while_a_descendant_holds_stdout() {
    let scratch = crate::test_support::private_tempdir();
    let binary = scratch.path().join("daemon");
    let holder = scratch.path().join("holder");
    fixture(
        &binary,
        &format!(
            "sleep 600 & echo $! > '{}'; printf report",
            holder.display()
        ),
    );
    let report = Launch::Binary(binary).self_check_for(crate::test_support::PATIENCE);
    let holder = fs::read_to_string(holder).unwrap();
    assert!(
        Command::new("kill")
            .arg(holder.trim())
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(report.unwrap(), b"report");
}

/// Writes executable fixture code at `path` without touching a real app.
fn fixture(path: &Path, source: &str) {
    fs::write(path, format!("#!/bin/sh\n{source}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn an_appimage_uses_its_launcher_and_daemon_mode_with_original_arguments() {
    let path = Path::new("/apps/Ensemblr.AppImage");
    let arguments = [
        OsString::from("--example"),
        OsString::from("value with spaces"),
    ];
    let command = Launch::Image(path.to_owned()).command(arguments.clone());
    assert_eq!(command.get_program(), path);
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        [
            OsStr::new("daemon"),
            OsStr::new("--"),
            &arguments[0],
            &arguments[1]
        ],
    );
    for name in ensemblr_base::appimage::LEAKED {
        assert!(
            command
                .get_envs()
                .any(|(key, value)| key == name && value.is_none())
        );
    }
}

#[test]
fn an_appimage_cannot_interpret_a_forwarded_flag_as_a_runtime_mode() {
    let command =
        Launch::Image("/apps/Ensemblr.AppImage".into()).command(["--appimage-mount".into()]);
    let first_long_option = command
        .get_args()
        .find(|arg| arg.as_encoded_bytes().starts_with(b"--"));
    assert_eq!(first_long_option, Some(OsStr::new("--")));
    assert!(
        command
            .get_envs()
            .any(|(name, value)| name == "TARGET_APPIMAGE" && value.is_none())
    );
}

#[test]
fn a_bundle_execs_its_daemon_without_launcher_arguments() {
    let path = Path::new("/Applications/Concierge.app/Contents/MacOS/concierge-daemon");
    let command = Launch::Binary(path.to_owned()).command([OsString::from("--example")]);
    assert_eq!(command.get_program(), path);
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["--example"]);
    assert_eq!(command.get_envs().count(), 0);
}
