//! Configuration and launcher fixtures for the daemon executable.

use std::ffi::OsString;
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::{
    append_output_to, client_command, config_directory, data_directory, log_file_path, parse_port,
    parse_switch,
};

#[test]
fn the_log_file_is_absolute_or_under_the_home_folder() {
    let home = Some(Path::new("/Users/me"));
    let path = |value: &str| log_file_path(value.as_ref(), home);
    let accepted = [
        (
            "~/Library/Logs/Concierge/daemon.log",
            "/Users/me/Library/Logs/Concierge/daemon.log",
        ),
        ("/var/log/concierge.log", "/var/log/concierge.log"),
    ];
    for (given, expected) in accepted {
        assert_eq!(path(given), Some(PathBuf::from(expected)), "{given:?}");
    }
    for refused in ["", "~", "~/", "daemon.log", "~other/daemon.log"] {
        assert_eq!(path(refused), None, "{refused:?}");
    }
    assert_eq!(log_file_path("~/daemon.log".as_ref(), None), None);
}

#[test]
fn the_log_files_folder_is_made_when_it_is_missing() {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("Logs/Concierge/daemon.log");

    // Only in a child, since it takes the process's standard error.
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "tests::the_log_file_child_writes_through_its_redirected_stderr",
        ])
        .env("CONCIERGE_TEST_LOG_FILE", &log)
        .status()
        .unwrap();

    assert!(status.success());
    let written = fs::read_to_string(&log).unwrap();
    assert!(written.contains("to the log file"), "{written:?}");
}

/// Run by the test above, in a process of its own.
#[test]
fn the_log_file_child_writes_through_its_redirected_stderr() {
    let Some(log) = std::env::var_os("CONCIERGE_TEST_LOG_FILE") else {
        return;
    };
    append_output_to(Path::new(&log)).unwrap();
    // Straight to the descriptor: the test harness captures `eprintln!`.
    std::io::stderr().write_all(b"to the log file\n").unwrap();
}

#[test]
fn the_terminal_client_goes_by_its_name_only_when_the_path_finds_the_same_file() {
    let directory = tempfile::tempdir().unwrap();
    let make = |name: &str| {
        let bin = directory.path().join(name);
        fs::create_dir(&bin).unwrap();
        bin
    };
    let package = make("package");
    let own = package.join("concierge");
    fs::write(&own, "").unwrap();
    let profile = make("profile");
    symlink(&own, profile.join("concierge")).unwrap();
    let other = make("other");
    fs::write(other.join("concierge"), "").unwrap();
    let empty = make("empty");
    let path = |directories: &[&Path]| std::env::join_paths(directories).unwrap();
    let command = |path: Option<OsString>| client_command(own.clone(), path.as_deref());

    assert_eq!(
        command(Some(path(&[&empty, &profile]))),
        PathBuf::from("concierge")
    );
    assert_eq!(command(Some(path(&[&other, &profile]))), own);
    assert_eq!(command(Some(path(&[&empty]))), own);
    assert_eq!(command(None), own);
}

#[test]
fn history_lives_under_the_users_data_directory() {
    let data = data_directory(Path::new("/home/user"));

    assert!(data.is_absolute());
    if cfg!(target_os = "macos") {
        assert_eq!(
            data,
            Path::new("/home/user/Library/Application Support/Concierge")
        );
        assert_eq!(config_directory(Path::new("/home/user")), data);
    } else {
        assert!(data.ends_with("concierge"));
    }
}

#[test]
fn the_warm_spare_switch_reads_the_usual_words() {
    for on in ["1", "on", "TRUE", " yes\n"] {
        assert_eq!(parse_switch(on), Some(true), "{on:?}");
    }
    for off in ["0", "off", "False", "no"] {
        assert_eq!(parse_switch(off), Some(false), "{off:?}");
    }
    for other in ["", "maybe", "2"] {
        assert_eq!(parse_switch(other), None, "{other:?}");
    }
}

#[test]
fn the_webhook_port_must_be_a_real_port() {
    assert_eq!(parse_port("48000"), Some(48000));
    assert_eq!(parse_port(" 48000\n"), Some(48000));
    for value in ["", "0", "http", "70000", "-1"] {
        assert_eq!(parse_port(value), None, "{value:?}");
    }
}
